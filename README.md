# server-expressjs

The central server behind **MCPluginManager**, published as `@mcengine/server-expressjs`.

An Express service holding the account and organization namespaces, the artifact catalogue
that organizations publish plugin and mod jars to, the scoped tokens a Minecraft server
authenticates downloads with, and the fleet control plane that tells each registered server
which version of which plugin it should be running.

## Key features

- Namespaces for users and organizations, with multi-device sessions and OAuth identities.
- A versioned artifact catalogue. One product page, one jar — enforced in the schema.
- Scoped API tokens for unattended downloads, stored only as digests.
- A fleet control plane: servers report what is installed, the panel says what should be.
- SQLite under test, PostgreSQL, MySQL and MariaDB in production, behind one set of
  repository interfaces.

## Quick start

[Run the server](skills/server-expressjs-run-server/SKILL.md) with Docker or Node 22.

## Skills

For using the server (each file is complete on its own):

- [Run the server](skills/server-expressjs-run-server/SKILL.md)
- [Call the central API](skills/server-expressjs-call-central-api/SKILL.md)
- [Manage central keys](skills/server-expressjs-manage-central-keys/SKILL.md)
- [Publish an artifact](skills/server-expressjs-publish-artifact/SKILL.md)
- [Download an artifact](skills/server-expressjs-download-artifact/SKILL.md)

For changing this repository:

- [Run the checks](.agents/skills/run-the-checks/SKILL.md)
- [Add an API module](.agents/skills/add-api-module/SKILL.md)
- [Add a central plugin family](.agents/skills/add-central-plugin-family/SKILL.md)
- [Add a database migration](.agents/skills/add-migration/SKILL.md)
- [Add an environment variable](.agents/skills/add-environment-variable/SKILL.md)
- [Maintain agent docs](.agents/skills/maintain-agent-docs/SKILL.md)

## Documentation

The full map is
[`wiki/`](wiki/).

Start here:

- [Project Overview](wiki/information/overview.md) — what this service is, the three
  repositories it sits between, and the four surfaces it exposes.

## Working with agents

See [`AGENTS.md`](AGENTS.md). This repository consumes a shared agent instruction set served
over the `lxagents-agents-base` MCP connector; it carries no copy of that set.

## License

See [`LICENSE`](LICENSE).
