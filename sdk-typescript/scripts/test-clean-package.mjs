import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { access, cp, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeNpmPackReport } from "./npm-pack-report.mjs";

const repositoryRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const temporaryRoot = await mkdtemp(join(tmpdir(), "tesatlas-clean-package-"));
const npmExecutable = process.platform === "win32" ? "npm.cmd" : "npm";
const validatorNames = [
  "validateHubClaim",
  "validateHubCurrent",
  "validateHubDiscovery",
  "validateHubDrives",
  "validateHubError",
  "validateHubHealth",
  "validateHubInvitation",
  "validateHubReady",
  "validateHubVehicles",
];

function run(executable, args, cwd) {
  return execFileSync(executable, args, { cwd, encoding: "utf8", stdio: "pipe" });
}

async function checkPreviousOutput() {
  const buildRoot = join(temporaryRoot, "managed");
  const outputRoot = join(buildRoot, "client");
  const previous = `${outputRoot}.teslatlas-sdk-owner.json`;
  const current = `${outputRoot}.tesatlas-sdk-owner.json`;
  const sentinel = join(outputRoot, "prior.txt");
  const owner = { product: "@teslatlas/sdk", sourceRoot: repositoryRoot, outputRoot };
  const build = () =>
    execFileSync(process.execPath, ["scripts/build.mjs", "--out-dir", outputRoot], {
      cwd: repositoryRoot,
      env: { ...process.env, CLEAN_DEVELOPMENT_BUILD_ROOT: buildRoot },
      stdio: "pipe",
    });

  await mkdir(outputRoot, { recursive: true });
  await writeFile(sentinel, "preserve");
  const refusal = /Refusing to replace external output/;
  assert.throws(build, refusal);
  for (const mismatch of [
    { sourceRoot: temporaryRoot },
    { outputRoot: buildRoot },
    { product: "@tesatlas/sdk" },
  ]) {
    await writeFile(previous, JSON.stringify({ ...owner, ...mismatch }));
    assert.throws(build, refusal);
    assert.equal(await readFile(sentinel, "utf8"), "preserve");
  }
  await writeFile(previous, JSON.stringify(owner));
  build();
  await access(join(outputRoot, "index.js"));
  await assert.rejects(access(sentinel), { code: "ENOENT" });
  assert.deepEqual(JSON.parse(await readFile(current, "utf8")), {
    ...owner,
    product: "@tesatlas/sdk",
  });

  // A stale legacy marker cannot override a different current owner.
  await writeFile(current, JSON.stringify({ ...owner, sourceRoot: temporaryRoot }));
  assert.throws(build, refusal);
  await access(join(outputRoot, "index.js"));
}

try {
  await checkPreviousOutput();
  const tarballs = [];
  const tarballPaths = [];
  for (const variant of ["clean", "stale"]) {
    const source = join(temporaryRoot, variant);
    await mkdir(source);
    // Deliberately omit every prior build output. Dependencies come from the caller's lock install.
    for (const path of [
      "src",
      "scripts",
      "docs",
      "LICENSE",
      "NOTICE",
      "README.md",
      "package.json",
      "package-lock.json",
      ".npmrc",
      "tsconfig.json",
      "tsconfig.build.json",
    ]) {
      await cp(join(repositoryRoot, path), join(source, path), { recursive: true });
    }
    // Copy rather than symlink so each tree resolves its own dependencies.
    await cp(join(repositoryRoot, "node_modules"), join(source, "node_modules"), {
      recursive: true,
      verbatimSymlinks: true,
    });
    if (variant === "stale") {
      await mkdir(join(source, "dist/generated"), { recursive: true });
      await writeFile(join(source, "dist/generated/hub-validators.d.ts"), "invalid stale types");
      await writeFile(join(source, "dist/obsolete.js"), "throw new Error('stale runtime');");
    }
    run(process.execPath, ["scripts/build.mjs"], source);
    const report = normalizeNpmPackReport(
      JSON.parse(run(npmExecutable, ["pack", "--json"], source)),
      "@tesatlas/sdk",
    );
    const tarball = join(source, report.filename);
    tarballPaths.push(tarball);
    tarballs.push(await readFile(tarball));

    const consumer = join(temporaryRoot, `consumer-${variant}`);
    const installed = join(consumer, "node_modules/@tesatlas/sdk");
    await mkdir(installed, { recursive: true });
    run("tar", ["-xzf", tarball, "--strip-components=1", "-C", installed], consumer);
    assert.deepEqual(
      await readFile(join(installed, "NOTICE")),
      await readFile(join(repositoryRoot, "NOTICE")),
    );
    await writeFile(join(consumer, "package.json"), '{"private":true,"type":"module"}\n');
    await cp(
      join(repositoryRoot, "tests/typecheck/public-package-api.ts"),
      join(consumer, "public-package-api.ts"),
    );
    await writeFile(
      join(consumer, "validators.ts"),
      `import type { HubClient } from "@tesatlas/sdk";
import { createHubClient as createNodeHubClient } from "@tesatlas/sdk/node";
import { ${validatorNames.join(", ")} } from "./node_modules/@tesatlas/sdk/dist/generated/hub-validators.js";
declare const options: Parameters<typeof createNodeHubClient>[0];
const clients: HubClient[] = [createNodeHubClient(options)];
void clients;
for (const validate of [${validatorNames.join(", ")}]) {
  const valid: boolean = validate({});
  const errors: unknown = validate.errors;
  // @ts-expect-error Validators must return boolean, not any or string.
  const invalid: string = validate({});
  void [valid, errors, invalid];
}
`,
    );
    await writeFile(
      join(consumer, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: {
          strict: true,
          skipLibCheck: false,
          noEmit: true,
          target: "ES2022",
          module: "NodeNext",
          moduleResolution: "NodeNext",
          types: [],
        },
        include: ["*.ts", "node_modules/@tesatlas/sdk/dist/**/*.d.ts"],
      }),
    );
    run(
      process.execPath,
      [join(repositoryRoot, "node_modules/typescript-7/bin/tsc"), "-p", "tsconfig.json"],
      consumer,
    );
    assert.equal(
      await readFile(join(installed, "dist/generated/hub-validators.d.ts"), "utf8"),
      await readFile(join(source, "src/generated/hub-validators.d.ts"), "utf8"),
      "Packed generated declaration must match its source",
    );
    for (const dependency of ["ajv", "ajv-formats"]) {
      await symlink(
        join(repositoryRoot, "node_modules", dependency),
        join(consumer, "node_modules", dependency),
        "junction",
      );
    }
    const exports = JSON.parse(
      run(
        process.execPath,
        [
          "--input-type=module",
          "--eval",
          `const validators = await import(${JSON.stringify(`${installed}/dist/generated/hub-validators.js`)});
console.log(JSON.stringify(Object.keys(validators).sort()));`,
        ],
        consumer,
      ),
    );
    assert.deepEqual(exports, validatorNames, "Generated runtime and consumer names must agree");
    assert(!report.files.some((file) => file.path === "dist/obsolete.js"));
  }
  assert.deepEqual(tarballs[0], tarballs[1], "Stale dist must not change package bytes");
  const lifecycleConsumer = join(temporaryRoot, "consumer-lifecycle");
  await mkdir(lifecycleConsumer);
  await writeFile(
    join(lifecycleConsumer, "package.json"),
    '{"name":"tesatlas-clean-consumer","private":true,"type":"module"}\n',
  );
  const installArguments = [
    "install",
    "--no-save",
    "--package-lock=false",
    "--ignore-scripts",
    "--no-audit",
    "--no-fund",
    tarballPaths[0],
  ];
  const importCheck = `
    const root = await import("@tesatlas/sdk");
    const node = await import("@tesatlas/sdk/node");
    if (typeof root.TesatlasError !== "function" || typeof root.createHubClient !== "undefined") throw new Error("invalid root exports");
    if (typeof node.createHubClient !== "function") throw new Error("invalid Node exports");
  `;
  const installed = join(lifecycleConsumer, "node_modules/@tesatlas/sdk");
  for (let attempt = 0; attempt < 2; attempt++) {
    await assert.rejects(access(installed), { code: "ENOENT" });
    run(npmExecutable, installArguments, lifecycleConsumer);
    await access(join(installed, "package.json"));
    run(process.execPath, ["--input-type=module", "--eval", importCheck], lifecycleConsumer);
    run(
      npmExecutable,
      [
        "uninstall",
        "--no-save",
        "--package-lock=false",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
        "@tesatlas/sdk",
      ],
      lifecycleConsumer,
    );
    await assert.rejects(access(installed), { code: "ENOENT" });
    assert.throws(() =>
      run(process.execPath, ["--input-type=module", "--eval", importCheck], lifecycleConsumer),
    );
  }
  console.log(
    `Clean and stale builds produced identical packs; packed declaration and native install/reinstall/removal consumers passed. SHA-256: ${createHash("sha256").update(tarballs[0]).digest("hex")}`,
  );
} finally {
  await rm(temporaryRoot, { recursive: true, force: true });
}
