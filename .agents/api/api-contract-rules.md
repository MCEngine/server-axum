---
name: API Contract Rules
description: The HTTP API is a contract for the clients of server-axum, and the docs that must change in the same commit as a route, schema, variable or guard.
tags:
  - agents/domain
  - area/api
related:
  - "[Add an API Module](../skills/add-api-module/SKILL.md)"
  - "[Add a Central Plugin Family](../skills/add-central-plugin-family/SKILL.md)"
  - "[Run the Checks](../skills/run-the-checks/SKILL.md)"
source-paths:
  - src/modules/
  - src/routes/
  - wiki/information/api-contract.md
  - wiki/information/central-api.md
  - wiki/information/central/
updated: 2026-12-05
---

# API Contract Rules

## Rules and Invariants

- `MCEngine/plugin-manager` (the Minecraft plugin) and `MCEngine/client-reactjs` (the web panel) are clients of the `/api/v1` HTTP API. ^contract-rule
- The MCEngine-family Minecraft plugins call the central routes under `src/modules/central/` with `database.type: central`.
- A change to a route, a payload or an error shape is a change those clients compile against. Update the contract page in the same commit, or a consumer breaks silently.

## Docs That Move With a Change

| Change | Update in the same commit |
|--------|---------------------------|
| A `/api/v1` route, payload or error shape | `wiki/information/api-contract.md` |
| A central plugin route | `wiki/information/central/{plugin}.md`, and `wiki/information/central-api.md` for what all share |
| A table, column or constraint | `wiki/information/data-model.md` |
| An environment variable | `src/config.rs`, `.env.example`, `wiki/environments/env.md` |
| The Dockerfile or the volume layout | `wiki/environments/deployment.md` |
| An upload or external-fetch guard | `wiki/security/artifact-upload.md` or `wiki/security/external-fetch.md` |
| A file under `.agents/` | `AGENTS.md` and the wikilinks to it: [Maintain Agent Docs](../skills/maintain-agent-docs/SKILL.md) |
