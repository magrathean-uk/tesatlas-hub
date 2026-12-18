import { createHash } from "node:crypto";
import { lstat, readdir, readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

const profiles = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../protocol/profiles/hub-http-v1",
);
export const profileRoot = join(profiles, "1.3.0");
export const readinessRoot = join(profiles, "1.3.1");
const baseDigest = "28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221";
const readinessDigest = "d7a0d695a7286f9497e512d0e4dbea0894d094c64abae36e4a21c9e445d53766";

async function sha256File(path) {
  return createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
}

async function listFiles(root, directory = root) {
  const files = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    const stat = await lstat(path);
    if (stat.isSymbolicLink())
      throw new Error(`Protocol profile must not contain symlinks: ${path}`);
    if (stat.isDirectory()) files.push(...(await listFiles(root, path)));
    else if (stat.isFile()) files.push(relative(root, path).split(sep).join("/"));
    else throw new Error(`Protocol profile holds a non-regular entry: ${path}`);
  }
  return files.sort();
}

function parseSha256Sums(text) {
  if (!text.endsWith("\n")) throw new Error("SHA256SUMS must end with a newline");
  const listed = new Map();
  for (const line of text.slice(0, -1).split("\n")) {
    const match = /^([0-9a-f]{64}) {2}(\S.*)$/u.exec(line);
    if (match === null) throw new Error("SHA256SUMS holds a malformed line");
    const [, digest, path] = match;
    if (
      isAbsolute(path) ||
      path.includes("\\") ||
      path.split("/").some((part) => part === "" || part === "." || part === "..") ||
      path === "SHA256SUMS"
    ) {
      throw new Error(`SHA256SUMS lists an unsafe path: ${path}`);
    }
    if (listed.has(path)) throw new Error(`SHA256SUMS lists a path twice: ${path}`);
    listed.set(path, digest);
  }
  return listed;
}

async function verifyDirectory(root, manifestDigest) {
  if (
    !(await lstat(root)).isDirectory() ||
    (await sha256File(join(root, "SHA256SUMS"))) !== manifestDigest
  ) {
    throw new Error("Protocol manifest identity mismatch");
  }
  const listed = parseSha256Sums(await readFile(join(root, "SHA256SUMS"), "utf8"));
  const present = (await listFiles(root)).filter((path) => path !== "SHA256SUMS");
  if (JSON.stringify([...listed.keys()].sort()) !== JSON.stringify(present)) {
    throw new Error("SHA256SUMS does not list exactly the files of the Protocol profile");
  }
  for (const [path, digest] of listed) {
    if ((await sha256File(join(root, path))) !== digest) {
      throw new Error(`Protocol profile hash mismatch: ${path}`);
    }
  }
  return JSON.parse(await readFile(join(root, "profile.json"), "utf8"));
}

export async function verifyProtocolInputs() {
  const profile = await verifyDirectory(profileRoot, baseDigest);
  const correction = await verifyDirectory(readinessRoot, readinessDigest);
  if (profile.profile_id !== "hub-http-v1@1.3.0" || profile.contract_version !== "1.3.0") {
    throw new Error("Protocol profile is not hub-http-v1@1.3.0");
  }
  if (
    correction.profile_id !== "hub-http-v1@1.3.1" ||
    correction.wire_profile_id !== profile.profile_id ||
    correction.base_profile_sha256 !== baseDigest ||
    correction.path !== "/readyz" ||
    correction.body_schema !== "ready.schema.json"
  ) {
    throw new Error("Unexpected readiness correction");
  }
}
