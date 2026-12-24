# Project Overview

[Back to README](../../README.md)

`server-axum` is the central server of MCPluginManager and of the MCEngine Minecraft plugins. Until version 0.8.2 it
was written in TypeScript and named `server-expressjs`.

## Who Calls It

| Client | What it is | API |
|---|---|---|
| [`MCEngine/plugin-manager`](https://github.com/MCEngine/plugin-manager) | The plugin that installs and updates the plugins of a Minecraft server | [`/api/v1`](api-contract.md) |
| [`MCEngine/client-reactjs`](https://github.com/MCEngine/client-reactjs) | The web panel, where people publish jars and manage servers | [`/api/v1`](api-contract.md) |
| CI jobs | Publish a version with a token | [`/api/v1`](api-contract.md) |
| The MCEngine plugins, such as MCEconomy, MCIdentity and MCRealm | Keep their data here with `database.type: central` | [Central Plugin API](central-api.md) |

All of them speak HTTP. Only this server touches the database.

## What It Is For

A Minecraft server operator with twenty plugins on four servers cannot easily tell which of them is out of date, and
where. The author of a plugin cannot easily bring a new jar to those servers. Organizations publish versioned jars
here, each server reports what it has installed, and the operator says in the panel what it should have. The plugin on
each server then does the difference.

A network of several servers has a second need: a player who changes servers wants to find the same money, items and
levels. The central plugin routes keep that data in one place.

## The Parts

- **Accounts.** A user or an organization, each with a unique handle. A user signs in with a password, and each device
  has a session of its own. Only an organization publishes.
- **Catalogue.** An organization owns products. A version of a product has exactly one jar, with its checksum and the
  platforms and Minecraft versions it runs on.
- **API tokens.** What a server or a CI job uses in place of a password. A token has scopes and can be revoked.
- **Fleet.** The registered Minecraft servers, the plugins they reported, and the versions they should have.
- **News.** Articles for the front page of the panel.
- **Central plugin data.** One family of routes and tables for each MCEngine plugin, and the central brain that answers
  questions of MCAgents.

## What It Does Not Do

It does not host Minecraft servers. It never runs, unpacks or changes a file it stores.
