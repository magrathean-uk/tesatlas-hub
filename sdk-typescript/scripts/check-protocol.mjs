import { execFileSync } from "node:child_process";
import { mkdtemp, readdir, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const repositoryRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const generatedRoot = join(repositoryRoot, "src/generated");
const generatedFiles = ["hub-protocol.ts", "hub-validators.d.ts", "hub-validators.js"];

// Generation checks both manifests before reading their schemas.
if (JSON.stringify((await readdir(generatedRoot)).sort()) !== JSON.stringify(generatedFiles)) {
  throw new Error("src/generated must hold exactly the generated Hub files");
}
const temporaryOutput = await mkdtemp(join(tmpdir(), "tesatlas-sdk-protocol-"));
try {
  execFileSync(process.execPath, ["scripts/generate-protocol.mjs"], {
    cwd: repositoryRoot,
    env: { ...process.env, TESATLAS_PROTOCOL_OUTPUT_DIR: temporaryOutput },
    stdio: "pipe",
  });
  for (const file of generatedFiles) {
    const regenerated = await readFile(join(temporaryOutput, file));
    if (!regenerated.equals(await readFile(join(generatedRoot, file)))) {
      throw new Error(`Protocol generated output mismatch: src/generated/${file}`);
    }
  }
} finally {
  await rm(temporaryOutput, { recursive: true, force: true });
}
console.log("Protocol hub-http-v1@1.3.0 with readiness 1.3.1 verified, generated output matches");
