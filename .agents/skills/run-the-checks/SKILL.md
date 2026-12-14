---
name: run-the-checks
description: Typechecks and tests server-expressjs with the package scripts. Use before every commit that changes src, test or configuration.
metadata:
  tags: agents/skill area/testing
  related: "testing-rules repository-map"
  updated: "2026-12-14"
---

# Run the Checks

Outcome: `tsc --noEmit` and the full Vitest suite pass.

## When to Use

- Before committing a change to `src/`, `test/` or configuration.

## Prerequisites

- Node 22 or later (`engines` in `package.json`) and dependencies installed from `package-lock.json`.

## Steps

1. Run both halves.
   ```bash
   npm run check
   ```
2. To run a half on its own:
   ```bash
   npm run typecheck
   npm test
   ```
3. To build the compiled output as production does:
   ```bash
   npm run build
   npm start
   ```
4. For watch mode without a build step: `npm run dev`.

## Verification

- `npm run check` exits with code 0. A task is verified only when both halves pass: [[testing-rules]].

## Related

- [[testing-rules|Testing Rules]]
