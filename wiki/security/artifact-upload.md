# Artifact Upload

[Back to README](../../README.md)

The server takes jars from the internet and gives them to Minecraft servers, which run them. Two rules keep the server
itself safe: **nothing a caller sends becomes part of a path, and no archive is ever unpacked.**

## What an Upload Goes Through

`PUT /api/v1/products/{id}/versions/{version}` checks in this order. The first failure ends the request, and nothing
stays stored.

| # | Check | Answer when it fails | Code |
|---|---|---|---|
| 1 | The caller has `artifact:write` and is `maintainer` of the organization | `403` | `src/modules/product/routes.rs` |
| 2 | One file, not over the largest file of the organization, and not more than 4 MB beside it. Counted while it arrives | `413 file_too_large`, `413 payload_too_large`, `400` | `src/http/multipart.rs` |
| 3 | The version and the other fields are valid, and no `version` is in the body | `400` | `src/modules/product/routes.rs` |
| 4 | The file starts like a zip, and its directory can be read | `422 not_a_jar` | `src/util/zip.rs` |
| 5 | No entry has an absolute path, a `..` or a symbolic link | `422 unsafe_archive` | `src/modules/product/jar.rs` |
| 6 | At most 20,000 entries, 1 GiB unpacked, and 200 times the size of the file, as the directory declares them | `422 archive_too_large` | `src/modules/product/jar.rs` |
| 7 | It has the descriptor of the product's `kind`, see below | `422 wrong_artifact_kind` | `src/modules/product/jar.rs` |
| 8 | The version is new | `409 version_exists` | `src/modules/product/service.rs` |
| 9 | The organization has room | `507 quota_exceeded` | `src/modules/product/service.rs` |

| `kind` | One of these files |
|---|---|
| `bukkit_plugin` | `plugin.yml`, `paper-plugin.yml` |
| `mod_client`, `mod_server` | `fabric.mod.json`, `META-INF/mods.toml`, `META-INF/neoforge.mods.toml` |

A form has at most 20 fields, or the answer is `400 too_many_fields`. A field has at most 128 KiB; what is over that is
dropped.

Checks 5 and 6 protect whoever unpacks the jar later. The server reads only the directory of the archive, so a zip bomb
has nothing to blow up here.

## Why the Path Is Safe

The server makes the name of the stored file itself (`src/storage/mod.rs`). The disk driver refuses any other name. The
name of the uploaded file is reduced to its last part, without control characters and quotes, and is only data: it is
stored in a column and sent in `Content-Disposition`.

## Why the Quota Holds

The room is taken by an update that fails over the quota, in the transaction that adds the version. Two uploads at once
cannot both take the last free megabyte.

The file is stored before the transaction. A failure can so leave a file that no version points to, but never a version
without its file.

## Verifying

| Rule | Test |
|---|---|
| A refused upload stores nothing | `cargo test --test server stores_nothing_of_an_upload_it_refuses` |
| Broken archives are refused | `cargo test --test server refuses_what_is_no_archive_or_a_broken_one` |
| Escaping paths, links and bombs are refused | `cargo test --test server refuses_an_archive_that_harms_who_unpacks_it` |
| The quota is charged and given back | `cargo test --test server charges_the_quota_and_gives_it_back` |
| Two requests at once count once | `cargo test --test server two_requests_at_once_count_once` |
| No path leads out of the storage folder | `cargo test --lib leaves_no_file_of_a_refused_stream_and_no_way_out_of_the_root` |

The directory has to lie right before the end record, as Java reads it, and hold exactly the entries it declares. A file
where the two could differ, and a zip64 file, is refused, so the checks see what the server will load.

## Ask Before You Change

- Any of the limits of check 6, because a real jar was refused. Bring the jar.
- Accepting an archive without a descriptor.
- Any way to skip the checksum, on either side.

## Open

- **There is no rate limit** on uploads and downloads. The quota limits what is stored, and a user
  owns at most 5 organizations; nothing limits the traffic. An upload also has no time limit, only a size.
- **Jars are not signed.** The checksum proves that a download is what this server has. It does not prove who uploaded
  it: whoever can write to the storage and the database can replace both.
- **Jars are not scanned.** The server says that a jar is the one its publisher uploaded, not that it is harmless.
- **A file can be left behind** when the database fails in the middle of an upload. Nothing cleans it up.
