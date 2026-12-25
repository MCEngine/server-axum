---
name: Domain Invariants
description: The account, organization and catalogue rules of server-axum that are domain facts, not permission checks to relax.
tags:
  - agents/domain
  - area/domain
related:
  - "[[persistence-rules]]"
  - "[[0002-version-addressed-by-path]]"
source-paths:
  - src/modules/identity/
  - src/modules/product/
updated: 2026-12-25
---

# Domain Invariants

Account, organization and catalogue facts that code must preserve.

* **Only organizations publish.** An account of type `user` never owns a product.
* **One product page carries exactly one jar.** Enforce it in the schema, not only in a
  handler. See [[persistence-rules]].
* **A channel with versions has a latest one.** Deleting the latest names the one before it, in
  the same transaction.
* **An account always keeps at least one way in.** Removing the last identity from an account
  with no password is refused. There is no support flow to undo it.
* **A version is addressed by its path.** Publishing is
  `PUT /api/v1/products/:id/versions/:version`, and a `version` in the body is refused rather
  than ignored. See
  [[0002-version-addressed-by-path]].
* **An org-owned token acts as the organization.** Its creator is recorded in the payload and
  in the organization's audit trail, which is the only record of which admin minted it.
