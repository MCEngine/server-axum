---
name: MCStory Delete and Rename
description: The central server deletes stories and achievements and renames achievements.
tags:
  - agents/history
date: 2027-01-02
related:
  - "[[repository-map]]"
---

# MCStory Delete and Rename

- Migration `045` adds `mcstory_achievement_types`, one title and description per achievement key.
- `DELETE /api/mcstory/stories/{id}`, `PUT` and `DELETE /api/mcstory/achievements/{key}`.
