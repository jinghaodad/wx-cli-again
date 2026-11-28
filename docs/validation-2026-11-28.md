# Linux Sidecar Validation - 2026-11-28

## Environment

- Host: Ubuntu 24.04.5 LTS, x86_64
- Container: `seansuny/wechat-selkies:4.1.1.8`
- WeChat package: `4.1.1.8`
- wx-cli: `0.7.1`
- Storage roots:
  - WeChat: `/data/wechat`
  - wx-cli: `/data/wx-cli-again`

The full installed-component inventory, local storage contract and daily
command guide is maintained in
[`server-environment-and-usage.md`](server-environment-and-usage.md).

## Build

- Rust stable `1.100.1`
- `cargo check`: passed
- `cargo test`: 145 passed, 0 failed
- `cargo build --release`: passed
- Release SHA-256:
  `26be0382b1ceaa6f208241a52baa425433305fb8bf6e180c19c59c3beb4c1153`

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
- `wx emoticons`: detected one favorite and one non-store emoticon metadata
  record after a sticker was received

## Image verification

After sending an image through WeChat:

- `wx history --type image` returned 1 image message.
- `wx attachments` returned 1 image attachment with an opaque attachment ID.
- `wx extract` completed with decoder `v2`.
- The encrypted `.dat` was 52,821 bytes.
- The decoded payload was 52,790 bytes in `hevc/wxgf` format.
- Output:
  `/data/wx-cli-again/exports/verification-image.hevc`

The Linux key path was derived from:

```text
.xwechat/net/kvcomm/monitordata_<uin>_<id>
AES key = md5(str(uin) + normalized_wxid)[:16]
xor key = uin & 0xff
```

## Sticker verification

After sending a sticker through WeChat:

- `wx history --type sticker` returned 1 sticker message.
- `wx emoticons` returned one favorite record and one non-store metadata
  record.
- Metadata included CDN, external, and encrypted URLs plus AES/auth-key
  availability flags without exposing the keys.
- WeChat cached the encrypted body and thumbnail under:

  ```text
  business/emoticon/Persist/<prefix>/<md5>
  business/emoticon/Thumb/<prefix>/<md5>.thumb
  ```

The current `emoticons` command validates metadata; local cache files were
checked separately on disk. Sticker body decryption/export is not part of this
release; the two cached files remain WeChat-encrypted and are not emitted as
plaintext.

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
