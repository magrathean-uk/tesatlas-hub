#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-only
//
// Tesla's stand-in and the alarm monitor of scripts/test-linux-recording.sh. Node standard library only.
//
//   stand-in.mjs serve CERT KEY HTTPS_PORT CONTROL_PORT   run both behind one https listener
//   stand-in.mjs seal  ENCRYPTION_KEY                     print the SQL of the recorder's stored login
//
// The Hub under test is the packaged program, which has no setting and no test door for Tesla's
// addresses. The guest's /etc/hosts names this host for them, and the guest trusts the test's own
// certificate authority, so the program connects here as it would to Tesla: HTTP/2 and TLS 1.3 to the
// sign-in service, https to the Owner API and a WebSocket to the stream.
//
// Everything is synthetic: car 101 of fixtures/history-recorder/two-car.sql on invented coordinates.
// The plain control listener is for the test alone, on loopback:
//   GET /state                        the counters, the car and the monitor as JSON
//   GET /set?car=parked|driving|charging|asleep   &login=ok|refused   &expires_in=SECONDS
//   GET /code                         a one-time sign-in code
import { createCipheriv, createHash, randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createSecureServer } from "node:http2";

const SOURCE_REFRESH = "synthetic-source-refresh-0001";
const ISSUER = "https://auth.tesla.com/oauth2/v3";
const PRODUCT = { id: 10101, vehicle_id: 20101, vin: "TEST0000X00000101", in_service: false, display_name: "Fixture 101" };

function accessToken(serial, seconds) {
  const part = (value) => Buffer.from(JSON.stringify(value)).toString("base64url");
  const exp = Math.floor(Date.now() / 1000) + seconds;
  return `${part({ alg: "none", typ: "JWT" })}.${part({ iss: ISSUER, exp, serial })}.c3ludGhldGlj`;
}

// The public ciphertext format that src/auth/source_token_envelope.rs describes.
function seal(key, text) {
  const nonce = randomBytes(12);
  const cipher = createCipheriv("aes-256-gcm", createHash("sha256").update(key).digest(), nonce);
  cipher.setAAD(Buffer.from("AES256GCM"));
  const body = Buffer.concat([cipher.update(text, "utf8"), cipher.final()]);
  const tag = Buffer.from("AES.GCM.V1");
  return Buffer.concat([Buffer.from([1, tag.length]), tag, nonce, cipher.getAuthTag(), body]).toString("hex");
}

function serve(certificate, key, httpsPort, controlPort) {
  const count = { token: 0, refused_token: 0, reused_refresh: 0, unauthorised: 0, products: 0, vehicle: 0, vehicle_data: 0, commands: 0, stream_sessions: 0, stream_frames: 0 };
  const car = { mode: "parked", since: Date.now(), miles: 100, metres: 0, added: 0, level: 50 };
  const login = { mode: "ok", serial: 1, expiresIn: 28800, refresh: SOURCE_REFRESH, spent: new Set(), access: new Set(), codes: new Set() };
  const monitor = { pings: 0, last: null, alarm: false, alarms: [] };
  const unknown = [];
  let drivenSeconds = 0;
  let chargedSeconds = 0;

  // The car moves with the clock, not with the questions asked.
  let ticked = Date.now();
  setInterval(() => {
    const now = Date.now();
    const seconds = (now - ticked) / 1000;
    ticked = now;
    if (car.mode === "driving") drivenSeconds += seconds;
    if (car.mode === "charging") chargedSeconds += seconds;
    // Two reports in a row missing, at one every five minutes and half a minute of timer accuracy.
    if (monitor.last !== null && !monitor.alarm && now - monitor.last > 11 * 60_000) {
      monitor.alarm = true;
      monitor.alarms.push({ raised: now, last: monitor.last, cleared: null });
    }
  }, 500).unref();

  const online = () => car.mode !== "asleep";
  const product = () => ({ ...PRODUCT, state: online() ? "online" : "asleep" });
  const miles = () => 100 + drivenSeconds * (30 / 3600);
  const latitude = () => -38.03 - drivenSeconds * 0.00012;
  const added = () => Math.round(chargedSeconds * (11 / 3600) * 100) / 100;
  const level = () => Math.min(90, 50 + Math.floor(added() / 0.1));

  function vehicleData() {
    const timestamp = Date.now();
    const driving = car.mode === "driving";
    const charging = car.mode === "charging";
    return {
      ...product(),
      drive_state: {
        timestamp, latitude: latitude(), longitude: -15.004, heading: 180, gps_as_of: Math.floor(timestamp / 1000),
        shift_state: driving ? "D" : null, speed: driving ? 30 : null, power: driving ? 15 : 0,
      },
      charge_state: {
        timestamp, battery_level: level(), usable_battery_level: level(), ideal_battery_range: level() * 2.5,
        battery_range: level() * 2.5, est_battery_range: level() * 2.2, charging_state: charging ? "Charging" : "Disconnected",
        charge_energy_added: added(), charger_power: charging ? 11 : 0, charger_voltage: charging ? 230 : 2,
        charger_actual_current: charging ? 16 : 0, charger_phases: charging ? 3 : null, charge_limit_soc: 90,
        fast_charger_present: false, time_to_full_charge: charging ? 1 : 0,
      },
      vehicle_state: { timestamp, odometer: miles(), locked: !driving, sentry_mode: false, is_user_present: driving, car_version: "2026.44.1 synthetic" },
      climate_state: { timestamp, inside_temp: 20, outside_temp: 10, is_climate_on: driving },
      vehicle_config: { timestamp, car_type: "model3", trim_badging: "74" },
    };
  }

  function answer(response, status, body) {
    const text = JSON.stringify(body);
    response.writeHead(status, { "content-type": "application/json" });
    response.end(text);
  }

  function token(response, body) {
    let form;
    try { form = JSON.parse(body); } catch { form = Object.fromEntries(new URLSearchParams(body)); }
    const fresh = form.grant_type === "authorization_code" && login.codes.delete(form.code);
    if (form.grant_type === "refresh_token" && login.spent.has(form.refresh_token)) count.reused_refresh += 1;
    const renewed = form.grant_type === "refresh_token" && form.refresh_token === login.refresh;
    if (login.mode !== "ok" || !(fresh || renewed)) {
      count.refused_token += 1;
      return answer(response, 401, { error: "invalid_grant", error_description: "synthetic refusal" });
    }
    count.token += 1;
    login.serial += 1;
    login.spent.add(login.refresh);
    login.refresh = `synthetic-refreshed-${String(login.serial).padStart(4, "0")}-${randomBytes(8).toString("hex")}`;
    const access = accessToken(login.serial, login.expiresIn);
    login.access = new Set([access]);
    return answer(response, 200, { access_token: access, refresh_token: login.refresh, id_token: "synthetic", expires_in: login.expiresIn, token_type: "Bearer" });
  }

  function request(incoming, response) {
    const url = new URL(incoming.url, "https://stand-in.test");
    const chunks = [];
    incoming.on("data", (chunk) => chunks.push(chunk));
    incoming.on("end", () => {
      const path = url.pathname;
      if (path.startsWith("/ping/")) {
        monitor.pings += 1;
        monitor.last = Date.now();
        if (monitor.alarm) { monitor.alarm = false; monitor.alarms.at(-1).cleared = monitor.last; }
        response.writeHead(200); response.end("ok\n");
        return;
      }
      if (path === "/oauth2/v3/token" && incoming.method === "POST") { token(response, Buffer.concat(chunks).toString()); return; }
      if (!path.startsWith("/api/1/")) { unknown.push(`${incoming.method} ${path}`); answer(response, 404, { error: "not found" }); return; }
      const bearer = (incoming.headers.authorization ?? "").replace(/^Bearer /, "");
      if (login.mode !== "ok" || !login.access.has(bearer)) { count.unauthorised += 1; answer(response, 401, { response: null, error: "invalid bearer token" }); return; }
      if (incoming.method !== "GET") { count.commands += 1; unknown.push(`${incoming.method} ${path}`); answer(response, 405, { error: "refused" }); return; }
      if (path === "/api/1/products") { count.products += 1; answer(response, 200, { response: [product()], count: 1 }); return; }
      if (path.endsWith("/vehicle_data")) {
        count.vehicle_data += 1;
        if (!online()) { answer(response, 408, { response: null, error: "vehicle unavailable: vehicle is offline or asleep" }); return; }
        answer(response, 200, { response: vehicleData() });
        return;
      }
      count.vehicle += 1;
      answer(response, 200, { response: product() });
    });
  }

  // The server's half of a WebSocket (RFC 6455): short text frames out, masked text frames in.
  function frame(opcode, payload) {
    const body = Buffer.from(payload);
    const head = body.length < 126 ? Buffer.from([0x80 | opcode, body.length]) : Buffer.from([0x80 | opcode, 126, body.length >> 8, body.length & 255]);
    return Buffer.concat([head, body]);
  }
  function stream(incoming, socket) {
    const accept = createHash("sha1").update(`${incoming.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
    count.stream_sessions += 1;
    const send = (value) => { if (socket.writable) socket.write(frame(1, JSON.stringify(value))); };
    send({ msg_type: "control:hello", connection_timeout: 30000 });
    let timer = null;
    let quiet = false;
    const end = () => { clearInterval(timer); timer = null; };
    const update = (tag) => {
      if (!online()) { send({ msg_type: "data:error", tag, error_type: "vehicle_disconnected", value: "synthetic" }); end(); return; }
      const driving = car.mode === "driving";
      // A parked car repeats nothing.
      if (!driving && quiet) return;
      quiet = !driving;
      const range = (level() * 2.5).toFixed(1);
      const row = [Date.now(), driving ? 30 : "", miles().toFixed(4), level(), 25, 180, latitude().toFixed(6), -15.004, driving ? 15 : 0, driving ? "D" : "P", range, range, 180];
      count.stream_frames += 1;
      send({ msg_type: "data:update", tag, value: row.join(",") });
    };
    let buffer = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      buffer = Buffer.concat([buffer, chunk]);
      for (;;) {
        if (buffer.length < 6) return;
        let size = buffer[1] & 127;
        let at = 2;
        if (size === 126) { size = buffer.readUInt16BE(2); at = 4; }
        if (size === 127) { socket.destroy(); return; }
        if (buffer.length < at + 4 + size) return;
        const mask = buffer.subarray(at, at + 4);
        const body = Buffer.from(buffer.subarray(at + 4, at + 4 + size)).map((byte, index) => byte ^ mask[index % 4]);
        const opcode = buffer[0] & 15;
        buffer = buffer.subarray(at + 4 + size);
        if (opcode === 8) { end(); socket.end(frame(8, body)); return; }
        if (opcode === 9) { socket.write(frame(10, body)); continue; }
        if (opcode !== 1) continue;
        const message = JSON.parse(body.toString());
        if (message.msg_type === "data:unsubscribe") { end(); continue; }
        if (message.msg_type !== "data:subscribe_oauth") continue;
        if (login.mode !== "ok" || !login.access.has(message.token)) { send({ msg_type: "data:error", tag: message.tag, error_type: "client_error", value: "Can't validate token. " }); continue; }
        end();
        quiet = false;
        timer = setInterval(() => update(message.tag), 1000);
      }
    });
    socket.on("close", end);
    socket.on("error", end);
  }

  const server = createSecureServer({ cert: readFileSync(certificate), key: readFileSync(key), allowHTTP1: true }, request);
  server.on("upgrade", stream);
  server.on("sessionError", () => {});
  server.on("tlsClientError", () => {});
  server.listen(httpsPort, "127.0.0.1");

  createServer((incoming, response) => {
    const url = new URL(incoming.url, "http://control.test");
    if (url.pathname === "/set") {
      const mode = url.searchParams.get("car");
      if (mode !== null) {
        if (mode === "charging") chargedSeconds = 0;
        car.mode = mode;
        car.since = Date.now();
      }
      login.mode = url.searchParams.get("login") ?? login.mode;
      login.expiresIn = Number(url.searchParams.get("expires_in") ?? login.expiresIn);
    }
    if (url.pathname === "/code") {
      const code = `synthetic-code-${randomBytes(16).toString("hex")}`;
      login.codes.add(code);
      response.end(`${code}\n`);
      return;
    }
    answer(response, 200, { now: Date.now(), count, car: { mode: car.mode, since: car.since, miles: miles(), added: added() }, login: { mode: login.mode, serial: login.serial }, monitor, unknown });
  }).listen(controlPort, "127.0.0.1");
  console.log("stand-in: ready");
}

const [command, ...rest] = process.argv.slice(2);
if (command === "serve" && rest.length === 4) {
  serve(rest[0], rest[1], Number(rest[2]), Number(rest[3]));
} else if (command === "seal" && rest.length === 1) {
  console.log(`DROP TABLE private.tokens;
CREATE TABLE private.tokens (id integer PRIMARY KEY, access bytea NOT NULL, refresh bytea NOT NULL);
REVOKE ALL ON private.tokens FROM PUBLIC;
INSERT INTO private.tokens VALUES (1, '\\x${seal(rest[0], accessToken(1, 28800))}', '\\x${seal(rest[0], SOURCE_REFRESH)}');`);
} else {
  console.error("usage: stand-in.mjs serve CERT KEY HTTPS_PORT CONTROL_PORT | seal ENCRYPTION_KEY");
  process.exit(64);
}
