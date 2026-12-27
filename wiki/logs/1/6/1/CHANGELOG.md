# Changelog 1.6.1

Released: 2026-12-27

Reports about a long range with many visits are much faster.

## Fixed

- Reading the second and every later page of events, stays and samples walked over all pages before it. With a million
  visits in a month, such a report could take minutes on PostgreSQL. A page now begins where the last one ended.

## Upgrading

Start this version on the same database. No migration, and every plugin that works with 1.6.0 works with it.
