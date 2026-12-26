# Changelog 1.2.0

Released: 2026-12-26

Names for accounts, deletion of an account that ended, and the settings of every plugin. MCLibs 0.9.0,
MCMultiverse 0.12.0, MCRealm 0.12.0, MCAgents 9.0.0, MCAgentsChat 0.14.0 and MCParty 0.1.0 need this version when they
store on the central server.

## Added

- An account of MCMultiverse or MCRealm can have a name, unique inside its type. Accounts can be searched by it.
- An account can be deleted with its pages, equipment, limits, membership and name. It is made for a disbanded party, a
  closed clan or a banned player.
- Every plugin can keep its settings here, so all game servers share them. An issued key needs the new scope `mclibs`.
- The agent mode a player chose in MCAgents 9.0.0 is stored.
- The parties of MCParty 0.1.0 can be stored here. An issued key needs the new scope `mcparty`.
- MCRealm can ask in which realms an account has items.

## Changed

- An open chat session of MCAgentsChat keeps the plugin it is about. The mode is gone.

## Upgrading

1. Back up the database.
2. Start the new version. It migrates the database by itself, and open chat sessions end.
3. Update MCAgentsChat to 0.14.0 at the same time. An older version cannot save its sessions here.
