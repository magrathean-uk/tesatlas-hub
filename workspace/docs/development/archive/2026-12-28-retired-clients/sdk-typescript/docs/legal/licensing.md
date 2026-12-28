# Licensing

The Tesatlas TypeScript SDK is licensed under the Apache License, Version
2.0. The complete, controlling licence text is in the repository root at
[`LICENSE`](../../LICENSE). The package metadata identifies the same licence as
`Apache-2.0`.

[`NOTICE`](../../NOTICE) at the repository root records the copyright holder and
the licence. Keep the root licence text and `NOTICE` unchanged when
distributing source or package artifacts. The Apache License includes
conditions for retaining applicable copyright, patent, trademark, and
attribution notices.

## Third-party components

The SDK has no runtime dependencies. Ajv (MIT), a development tool, writes the
validators in `src/generated/`, which call the SDK's own checks in
`src/http/schema-checks.ts`.

The development tools in `devDependencies` (Ajv, Biome, TypeScript, Vite, Vitest
and their dependencies) are not part of the package. Some are under other
licences, including MPL-2.0 for Lightning CSS, which Vite uses. They are not
bundled into `dist/`.
