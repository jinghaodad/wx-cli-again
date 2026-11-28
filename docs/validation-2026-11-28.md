# Linux Sidecar Validation - 2026-11-28

## Environment

- Host: Ubuntu 24.04.5 LTS, x86_64
- Container: `seansuny/wechat-selkies:4.1.1.8`
- WeChat package: `4.1.1.8`
- wx-cli: `0.7.0`
- Storage roots:
  - WeChat: `/data/wechat`
  - wx-cli: `/data/wx-cli-again`

## Build

- Rust stable `1.100.1`
- `cargo check`: passed
- `cargo test`: 143 passed, 0 failed
- `cargo build --release`: passed
- Release SHA-256:
  `9ea4f0d6c44b719f9c7746871369b474eea016ea433b1726acadcf8723fa99cf`

The Windows MSVC `cargo check` could not run on the Linux host because the
Microsoft `lib.exe` toolchain is not installed. Linux compilation and tests do
not depend on that toolchain.

## Live integration

The one-shot launcher was tested with:

- shared WeChat PID namespace
- `CAP_SYS_PTRACE`
- WeChat data mounted read-only
- state stored under `/data/wx-cli-again/runtime/wx-cli`
- `--network none`

Verified results:

- `wx init`: 15/15 database keys matched
- `wx doctor`: WeChat process, config, keys, critical shards and SQLCipher
  online-open checks passed
- `wx sessions`: returned current sessions
- `wx history`: returned message count, message types, content fields and
  freshness metadata
- `wx search`: used `message_fts` content tables successfully
- `wx unread`: returned unread session count
- `wx export`: produced valid JSON and was cleaned up after verification
- `wx emoticons`: command completed and returned empty metadata sections for
  this account, whose local emoticon tables contain no package/custom records

## Image limitation in this test account

The account had no local files under `msg/attach`, so an actual V2 image could
not be end-to-end extracted during this validation. The candidate-key scanner
has unit coverage using a generated V2 template and is wired to the existing
legacy/V1/V2 decoders. Retest with a locally downloaded image before relying on
image extraction.

## Sticker limitation in this test account

The account had no sticker messages or emoticon package rows. The
`emoticon.db` schema was verified with seven expected metadata tables, and the
new parser has fixture tests. Populated-account behavior should be retested
after receiving sticker messages or installing an emoticon package.

## File permissions

After launcher cleanup:

```text
.wx-cli          0700
cache/           0700
config.json      0600
all_keys.json    0600
shard-meta.json  0600
daemon.log       0600
cache/*.db       0600
```
