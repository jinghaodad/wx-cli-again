# message-sync validation — 2026-12-03

## Environment

- Linux x86_64
- Rust 1.85.0
- WeChat DB accessed through the existing read-only sidecar mount
- Temporary test binary; production `wx` binary was not replaced
- Independent state file:
  `/wx-runtime/.wx-cli/message_sync_validation_recent_20261203.json`

## Automated checks

```text
cargo check --offline
cargo test --offline
```

Result:

- build succeeded;
- 159 tests passed, 0 failed;
- new tests cover chat-type filtering, stable message IDs, same-timestamp
  cursor ordering, catalog additions for a friend and a group, and renames.

`cargo check --target x86_64-pc-windows-msvc` was also attempted with the
Windows standard library installed. It stopped in third-party native build
scripts because this Linux host has no MSVC C compiler, Windows `perl` and
`lib.exe`; no Rust source diagnostic was produced. Native Linux compilation and
the cross-platform-independent message-sync code paths are covered by the
passing test suite.

## Real database checks

### Baseline

Command:

```bash
wx message-sync --json \
  --state /wx-runtime/.wx-cli/message_sync_validation_20261203.json \
  --filter private,group \
  --include-recent \
  --overlap-seconds 900 \
  --limit 50
```

Result:

- `baseline=true`
- `complete=true`
- catalog contains 14 chats: 13 contacts plus one discovered group
- no scan errors
- no unknown shards or unmapped message tables

### Recent-history read and pagination

Command:

```bash
wx message-sync --json \
  --state /wx-runtime/.wx-cli/message_sync_validation_recent_20261203.json \
  --filter private,group \
  --include-recent \
  --overlap-seconds 86400 \
  --limit 50
```

Result:

- read 50 messages from the private chat and the existing group;
- returned stable `message_id` values;
- `complete=false`, `has_more=true` as expected at the page limit;
- the previously delayed group message was present with timestamp
  `2026-12-03 21:51` and `local_id=143`.

The next call used the same state file, no `--include-recent`, and
`--limit 100`:

- returned 54 previously undelivered messages;
- `has_more=false`;
- `complete=true`;
- messages returned by the first page were not duplicated.

A third call with the same state and a 900-second overlap returned:

- `count=0`;
- `has_more=false`;
- `complete=true`;
- no scan errors, unknown shards or unmapped tables.

### Idempotence

The validation state file was used for both calls. The overlap window was
86400 seconds, which deliberately re-read the same message tables. Previously
returned message IDs were filtered, confirming the overlap reconciliation and
the caller-facing at-least-once dedup behavior.

## What was not tested

No real friend or group was created during validation. New friend/group
discovery is covered by unit tests over the catalog diff, and the runtime
catalog source is exercised against the existing contacts, group and session
database. Creating or deleting production chats was intentionally avoided.
