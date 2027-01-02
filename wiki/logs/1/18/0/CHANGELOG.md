# Changelog 1.18.0

Released: 2027-01-02

The central server keeps which AI models an account chose for text, pictures, video and the other kinds of work.

## Added

- Routes under `/api/mcagents/modalities` for the model of each kind of AI work and whether it is on. MCAgents 12.0.0 needs
  them. See [MCAgents](../../../../information/central/mcagents.md).

## Removed

- `/api/mcagents/sessions`, which kept one model for each account, and `/api/mcagents/logs`, which kept conversations.

## Upgrading

Update MCAgents to 12.0.0 at the same time. The update deletes the conversations that MCAgents stored here and the models
that accounts chose, so everybody chooses their model again. Make a copy of the database first when you want to keep them.
