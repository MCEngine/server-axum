---
name: 2026-12-05 Update Agent Docs
description: Rebuilt AGENTS.md and .agents/ to follow the agent docs rules.
tags:
  - agents/history
  - area/agent-docs
date: 2026-12-05
related:
  - "[Maintain Agent Docs](../../../skills/maintain-agent-docs/SKILL.md)"
---

# 2026-12-05 Update Agent Docs

## Summary

Reorganized the agent docs into domain folders, moved task records into history and decision records into decisions, and added state, skills and the maintenance skill. Docs only, no code or version change.

## Changes

- Created: `docker/container-image.md`, `skills/testing/run-the-checks.md`, `skills/agent-docs/maintain-agent-docs.md`, `state/open-work.md`, `state/known-issues.md`, `decisions/decisions-index.md`, `history/history-index.md` and this entry.
- Updated: `AGENTS.md`; the four existing skills; `.gitignore` (adds `.agents/plans/`, new decision path in a comment); `Dockerfile` (comment path only); `README.md` and `wiki/information/overview.md` (links to moved files).
- Moved: `wiki/context/repository-map.md` to `architecture/repository-map.md`; `database/persistence.md` to `database/persistence-rules.md`; `rules/testing.md` to `testing/testing-rules.md`; `rules/repository.md` to `api/api-contract-rules.md`; `memory/state/repository-state.md` to `state/project-status.md` (rewritten from `package.json`); eight `memory/decisions/*.md` records to `decisions/0001` to `0008`; nineteen `memory/tasks/*.md` records to `history/2026/{09,10,11}/` with their content kept.
- Removed: `index/*` (replaced by `AGENTS.md`).

## Verification

- `npm run check`: not run.

## Agent Docs Updated

- [[project-status]]: Last Change link
