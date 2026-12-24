---
name: Open Work
description: Work that is in progress or planned for this repository, with the evidence for each item.
tags:
  - agents/state
updated: 2026-12-24
---

# Open Work

## In Progress

Nothing.

## Planned

- [ ] Rate limiting under `/api/v1`: the contract specifies limits and nothing enforces them. evidence: [[repository-map]], `wiki/security/artifact-upload.md`
- [ ] Artifact signing: needs the client side to carry a public key. evidence: `wiki/security/artifact-upload.md`
- [ ] Table constraints for the references on MySQL. evidence: [[known-issues#^mysql-references]]
- [ ] A relative wallet action. evidence: [[known-issues#^set-wallet]]
- [ ] An OAuth provider redirect; linking and sign-in already work beneath it. evidence: [[0008-no-cors-layer]]
- [ ] A CI workflow that tests and builds the image. evidence: [[container-image]]
