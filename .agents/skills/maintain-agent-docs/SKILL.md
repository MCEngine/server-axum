---
name: maintain-agent-docs
description: How AGENTS.md and the .agents/ docs of this repository are organized, and the steps to keep them current. Use at the start and end of every task that changes the repository.
metadata:
  tags: agents/skill area/agent-docs
  updated: "2026-12-24"
---

# Maintain Agent Docs

Outcome: `AGENTS.md` and `.agents/**` stay accurate after every change to this repository.

## Scope

- `AGENTS.md` and all of `.agents/**` are written for AI agents. Human-facing docs are `README.md` and `wiki/`; do not copy them into `.agents/`.
- These docs cover only this repository. Describe `MCEngine/plugin-manager`, `MCEngine/client-reactjs` and the MCEngine-family plugins only at the contract level, as plain text, and never link into them.

## Folder Map

| Folder | Holds |
|--------|-------|
| `architecture/` | Repository map, app composition |
| `api/` | API contract rules and docs that move with a change |
| `database/` | Persistence rules |
| `security/`, `domain/` | Security and domain invariants |
| `testing/` | Testing rules and guards |
| `docker/` | The container image |
| `skills/{skill-name}/SKILL.md` | Procedures for changing this repository, one folder per skill. |
| `state/` | `project-status.md`, `open-work.md`, `known-issues.md` |
| `history/` | `history-index.md` and `{YYYY}/{MM}/{YYYY-MM-DD}-{slug}.md`, append-only |
| `decisions/` | `decisions-index.md` and `{NNNN}-{slug}.md` |
| `plans/` | Local working plans, git-ignored, not agent docs |

## Skills

- `.agents/skills/` is for changing this repository. The root `skills/{skill-id}/SKILL.md` files are for users of the server and are published on the website: public contract only, never a secret.
- Every skill in both places must be followable with only its `SKILL.md`: inline the facts, one job each, links only as optional "Related".
- When a route, credential, error, scope or setting that a `skills/` file shows changes, change that file in the same commit.

## Naming, Links and Frontmatter

- File names are lowercase kebab-case `.md` and unique across all of `.agents/`, except each `SKILL.md`.
- Inside `.agents/`, link with wikilinks by file name, such as `[[app-structure]]` or `[[app-structure|Application Structure]]`. Escape the pipe as `\|` in tables. Quote wikilinks in YAML.
- `AGENTS.md` uses relative Markdown links only.
- Name source files by repository-relative path in inline code, never by wikilink.
- Every file starts on line 1 with frontmatter: `name` (Title Case), `description`, then optional `tags`, `aliases`, `related`, `updated`, `date`, `status`, `source-paths`.
- Exactly one type tag: `agents/entry`, `agents/overview`, `agents/domain`, `agents/skill`, `agents/state`, `agents/history` or `agents/decision`.

## Steps

1. Before the task, read `AGENTS.md`, then the three state files, then the docs whose `source-paths` cover the paths you will touch.
2. While working, update the owning doc as soon as a change makes it wrong. Keep these in step in the same commit: `/api/v1` with `wiki/information/api-contract.md`, central routes with `wiki/information/central/{plugin}.md`, tables with `wiki/information/data-model.md`, variables with `src/config.rs`, `.env.example` and `wiki/environments/env.md`, the Dockerfile with `wiki/environments/deployment.md`, upload or fetch guards with `wiki/security/`.
3. When you add, move or remove an agent file, fix `AGENTS.md` and every wikilink to it.
4. At the end, write `history/{YYYY}/{MM}/{YYYY-MM-DD}-{slug}.md` and add it to the top of `history-index.md`.
5. Update `project-status.md` (snapshot, health, Last Change), remove finished items from `open-work.md` and fixed items from `known-issues.md`, and set `updated` with `date +%F`.
6. From the repository root, both commands must print nothing:
   ```bash
   find .agents -name '*.md' ! -name SKILL.md -exec basename {} \; | sort | uniq -d
   for f in AGENTS.md $(find .agents -name '*.md' -not -path '.agents/plans/*'); do head -n1 "$f" | grep -qx -- '---' || echo "$f"; done
   ```
   Then confirm every wikilink target matches a file name and every link in `AGENTS.md` resolves.
