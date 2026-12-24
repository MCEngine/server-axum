---
name: Open Work
description: Work that is in progress or planned for this repository, with the evidence for each item.
tags:
  - agents/state
updated: 2026-12-24
---

# Open Work

## In Progress

- [ ] Port the remaining modules from `legacy-ts/`, then delete it. evidence: [[module-porting]]
- [ ] Rewrite the wiki, `README.md` and `skills/` for the Rust server and its new name. evidence: [[0009-rust-and-axum]]

## Planned

- [ ] Rate limiting: the contract specifies limits and nothing enforces them. evidence: [[repository-map]], `wiki/security/artifact-upload.md`
- [ ] Artifact signing: needs the client side to carry a public key. evidence: `wiki/security/artifact-upload.md`
- [ ] Redirect re-validation and a DNS-pinning fetch agent for external fetches. evidence: `wiki/security/external-fetch.md`
- [ ] An OAuth provider redirect; linking and sign-in already work beneath it. evidence: [[0008-no-cors-layer]]
- [ ] A CI workflow that builds and pushes the image. evidence: [[container-image]]
