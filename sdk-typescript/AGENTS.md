# Tesatlas TypeScript client

The Node.js client for the Hub's read API (`src/hub`). `../AGENTS.md` applies too. It has no browser client and no vehicle commands, it is not published, and it keeps its Apache-2.0 licence.

- Types come from the contract in `../protocol`. Run `npm run protocol:generate` to renew them and never edit a generated file by hand, because that hides a mismatch.
- The caller owns credential storage. Keep typed errors, ETags and the binding of cursors to their request.
- Pairing checks normal TLS trust, the host name and the certificate pin of the invitation on one connection. Never add a way around one of the three.
- Public names are `camelCase`.

Check with `npm run build`, then the smallest that fits: `npm run typecheck`, `npm run test:unit` or `npm run protocol:check`. `npm run verify` runs them all. None of them proves a live Hub.
