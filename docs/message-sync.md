# Reliable message synchronization

`wx message-sync` is the cursor-based, reliability-oriented message reader. The
existing `wx new-messages` command remains available for compatibility.

## Why it exists

`new-messages` uses a mixture of session-index timestamps and message-shard
file mtimes. Under WAL/session-index skew, that indirect change signal can
arrive late. `message-sync` treats message rows as the source of truth and
uses other databases only to discover chats.

The command provides:

- independent per-chat `(create_time, local_id)` cursors;
- direct reads from each `Msg_<md5>` table;
- a stable `message_id` for at-least-once delivery;
- an overlap window for messages persisted late;
- contact, group, session and persisted-chat catalog discovery;
- periodic full-shard audit for unmapped or index-delayed chats;
- explicit completeness and error metadata.

## Usage

The default state file is `~/.wx-cli/message_sync_state.json`.

```bash
# First run: establish a baseline and return no old history
wx message-sync --json --filter private,group

# First run with a 15-minute lookback
wx message-sync --json --filter private,group \
  --include-recent --overlap-seconds 900

# Subsequent runs use the saved cursor
wx message-sync --json --filter private,group

# Isolate consumers with separate state files
wx message-sync --state ~/.wx-cli/bot-a-state.json --json

# Force an immediate audit of every known message shard
wx message-sync --json --audit
```

`--filter` accepts `private`, `group`, `official`, `folded` and `all`.
`--chat` can pin an additional chat by display name or username.

## Output

The important top-level fields are:

- `messages`: new or reconciled messages.
- `catalog_changes`: newly discovered or renamed friends/groups.
- `baseline`: whether this call established a new baseline.
- `complete`: whether all required scans succeeded and no backlog remains.
- `has_more`: call again to drain the remaining messages.
- `meta.mode`: `baseline`, `incremental` or `audit`.
- `meta.unknown_tables`: message tables that could not be mapped to a username.
- `meta.unknown_shards`: on-disk shards for which the daemon has no key.
- `meta.errors`: scan errors.

Every message contains `message_id`. Delivery is at-least-once, so consumers
must deduplicate on this value. The ID is based on chat username, message
timestamp, local ID and server ID when present.

## Cursor and overlap

Each chat cursor is:

```json
{
  "create_time": 1796305912,
  "local_id": 143
}
```

The cursor advances only after rows are successfully read. With
`--overlap-seconds 900`, each scan also checks the preceding 15 minutes for a
row that became visible after the cursor had advanced. Previously emitted IDs
are retained in the state file and filtered from the overlap.

## New friends and groups

The live chat catalog is the union of:

1. `contact.db.contact`;
2. `contact.db.chat_room` (membership and group metadata);
3. `session.db.SessionTable`;
4. chats already present in the state cursor;
5. explicit `--chat` values.

When a friend or group first appears, it is reported in `catalog_changes` and
added to the tracked set. Its initial read starts at the overlap window rather
than dropping the first message.

If a message table cannot yet be mapped to a username, it is never silently
ignored. It is returned in `meta.unknown_tables` and `complete=false`. Once the
contact or session index records the username, the chat is discovered and the
table is scanned.

## Audit mode

Every tenth invocation runs an audit of all known `message_*.db` shards. Audit
checks every `Msg_<md5>` table for rows newer than the corresponding cursor,
even when `SessionTable.last_timestamp` did not move. `--audit` forces this
behavior immediately.

The audit also detects tables that cannot yet be mapped. A daemon restart can
trigger a fresh audit by using `--audit` once.

## Reliability boundary

For any chat whose username is resolvable through contacts, group metadata or
the session index, a row visible in the SQLCipher message DB/WAL is returned at
least once within an incremental or audit cycle.

No local reader can return a message before WeChat has persisted it. A brand
new friend or group whose username is not yet present in any local catalog and
whose `Msg_<md5>` table cannot be mapped is reported as incomplete instead of
being treated as “no new messages”.

## Migration

1. Run `message-sync` without `--include-recent` once to establish a baseline.
2. Switch the consumer to call `message-sync` on its normal polling interval.
3. Persist the state file across service restarts.
4. Treat `meta.complete=false` as retryable and inspect `unknown_tables`,
   `unknown_shards` and `errors`.
5. Keep `new-messages` during a shadow period if the caller needs a fallback.
