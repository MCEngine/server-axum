---
name: 2027-01-02 Profession Wear History
description: Wear history routes of MCIdentityProfessions, 1.10.0.
---

# Profession Wear History

- Migration 046 replaces `mcidentity_profession_logs` with `mcidentity_profession_wears`.
- `/api/mcidentity/v1/profession-wears` records wears, adds online time, answers totals and newest wears.
- Totals are added up in Rust, because a SQL sum has another type on each provider.
