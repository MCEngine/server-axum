---
name: 2026-12-14 Convert Skills To SKILL.md
description: Moved every repository skill to one folder per skill at .agents/skills/{skill-name}/SKILL.md and updated all links.
tags:
  - agents/history
  - area/agent-docs
date: 2026-12-14
---

# 2026-12-14 Convert Skills To SKILL.md

## Summary

Repository skills lived in `.agents/skills/{group}/{name}.md`. Each now lives in its own folder, `.agents/skills/{name}/SKILL.md`, with `name`, `description` and `metadata` frontmatter, as the repository skills layout requires. No code, build file or version changed.

## Changes

- Moved: every `.agents/skills/{group}/{name}.md` to `.agents/skills/{name}/SKILL.md`, with `git mv`. The empty group folders are gone.
- Updated: the skill frontmatter (`tags`, `related` and `updated` moved under `metadata`), and every link to a skill in `AGENTS.md`, `.agents/` and the wiki. Skill wikilinks became relative Markdown links.

## Verification

- No link to an old skill path remains outside history records.
- Build not run: only agent docs changed.
