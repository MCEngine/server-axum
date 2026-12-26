# Changelog 1.3.0

Released: 2026-12-26

Stores how many agents and rounds each player of MCAgents allows. MCAgents 10.0.0 needs this version when it stores on
the central server.

## Added

- The limits a player chose in MCAgents are stored: how many slaves may work for the player, and how many rounds an
  agent may take.

## Upgrading

1. Back up the database.
2. Start the new version. It migrates the database by itself.
