---
name: Agent Limits
description: The central server stores how many slave agents and rounds an account allows.
tags:
  - agents/history
date: 2026-12-26
related:
  - "[[persistence-rules]]"
---

# Agent Limits

- `mcagents_limits` (migration 036) with `GET` and `POST /api/mcagents/limits`, for MCAgents 10.0.0. `amount` 2147483647 means no limit.
