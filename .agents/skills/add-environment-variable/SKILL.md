---
name: add-environment-variable
description: Adds a configuration key to src/config.rs and passes it to the code that needs it. Use when a new setting is required.
metadata:
  tags: agents/skill area/config
  related: "app-structure testing-rules api-contract-rules"
  updated: "2026-12-24"
---

# Add an Environment Variable

Outcome: A validated environment key, documented and tested.

## When to Use

- A new runtime setting is needed.

## Steps

1. **Declare it.** Add a field to `Config` in `src/config.rs` and read it in `Config::load` with its bounds and default.
2. **Use it** through `app.config`. Nothing else reads the environment.
3. **Writable paths.** A key that names a directory belongs in `writable_directories` in `src/util/writable.rs`, and its default in the `Dockerfile` belongs under the volume.
4. **Test it** in `mod tests` of `src/config.rs` with `test_config(&[("KEY", "value")])`.
5. **Document it** in `.env.example` and `wiki/environments/env.md` in the same commit, and in `wiki/environments/deployment.md` if the image sets it. A key for operators also goes in the published skill that runs the server, in `skills/`.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
