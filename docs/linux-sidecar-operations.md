# Linux / Docker Sidecar Operations

This document describes the supported deployment for a headless Linux host
running WeChat in a Docker container. It covers system composition, local
storage, installation, daily usage, image/sticker behavior, security
boundaries and recovery.

## Architecture

```text
WeChat Selkies container
  ├── /usr/bin/wechat
  ├── Xvfb, nginx, Selkies
  └── /config/xwechat_files/<account>/db_storage
                │
                │ shared PID namespace + read-only data mount
                ▼
wx-cli sidecar (one-shot container)
  ├── wx CLI / wx-daemon
  ├── /proc/<wechat-pid>/mem  (CAP_SYS_PTRACE)
  ├── SQLCipher read-only queries
  └── /wx-runtime/.wx-cli/{config,keys,cache,socket}

Host
  ├── /data/wechat          WeChat client and account data
  └── /data/wx-cli-again    source, build, binary and wx-cli state
```

The sidecar is not part of the WeChat image and does not modify the WeChat
container. It joins the WeChat PID namespace so the Linux key scanner can read
the already-open SQLCipher keys, and mounts WeChat data read-only.

## Storage contract

The two applications use separate roots:

```text
/data/wechat/
  └── config/                        WeChat/Selkies persistent state

/data/wx-cli-again/
  ├── src/                           project source
  ├── docs/                          architecture and operating rules
  ├── scripts/wx-linux-sidecar.sh    supported launcher
  ├── bin/wx                         built release binary
  ├── exports/                       explicit user exports
  ├── target/                        Rust build output
  ├── .cargo/ .rustup/               project-local Rust toolchain
  └── runtime/wx-cli/
      ├── .wx-cli/config.json        container-visible DB path
      ├── .wx-cli/all_keys.json      SQLCipher raw keys
      ├── .wx-cli/cache/             decrypted cache used by the daemon
      └── .wx-cli/daemon.*           socket, PID and log
```

Do not copy `runtime/`, exported chats, keys or decrypted databases into
`/data/wechat`. Do not commit them to Git.

Recommended permissions:

```text
runtime/wx-cli          0700 root
runtime/wx-cli/.wx-cli  0700 root
all_keys.json           0600 root
config.json             0600 root
exports/                0750 root
```

The CLI sets `umask(077)` on Unix. The launcher also creates its persistent
directories with restrictive permissions.

## Build prerequisites

Ubuntu 24.04:

```bash
sudo apt-get install -y build-essential pkg-config cmake perl curl
```

The project-local Rust toolchain is installed under:

```text
/data/wx-cli-again/.cargo
/data/wx-cli-again/.rustup
```

Using a project-local toolchain keeps the host Rust installation independent
from this application.

## Build and install

```bash
cd /data/wx-cli-again
export RUSTUP_HOME=/data/wx-cli-again/.rustup
export CARGO_HOME=/data/wx-cli-again/.cargo
export PATH="$CARGO_HOME/bin:$PATH"

cargo --config 'source.crates-io.replace-with="rsproxy-sparse"' \
      --config 'source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"' \
      build --release

install -m 0755 target/release/wx bin/wx
bin/wx --version
```

## Initialize keys

The launcher derives the active account path automatically. There is one
supported account per runtime state directory.

```bash
cd /data/wx-cli-again
sudo scripts/wx-linux-sidecar.sh init
sudo scripts/wx-linux-sidecar.sh doctor --json
```

Initialization requires:

- `wechat-selkies` is running and logged in.
- The sidecar has `CAP_SYS_PTRACE`.
- The sidecar shares the WeChat PID namespace.
- `/data/wechat/config` contains exactly one `<account>/db_storage`.

A healthy `4.1.1.8` account normally reports all database keys present and no
critical missing shards.

## Daily usage

```bash
cd /data/wx-cli-again

sudo scripts/wx-linux-sidecar.sh sessions --json
sudo scripts/wx-linux-sidecar.sh unread --json
sudo scripts/wx-linux-sidecar.sh history "<chat>" -n 50 --json
sudo scripts/wx-linux-sidecar.sh search "<keyword>" -n 20 --json
sudo scripts/wx-linux-sidecar.sh contacts --json
sudo scripts/wx-linux-sidecar.sh emoticons --json
sudo scripts/wx-linux-sidecar.sh stats "<chat>" --json
```

Each invocation starts a clean one-shot sidecar. The launcher stops the daemon
before the container exits, preventing stale sockets and PIDs after a host
reboot or image recreation.

### Explicit export

The launcher mounts `/data/wx-cli-again/exports` as `/exports`:

```bash
sudo scripts/wx-linux-sidecar.sh export "<chat>" \
  --format json --output /exports/chat.json
```

The host file is:

```text
/data/wx-cli-again/exports/chat.json
```

## Image behavior

`wx attachments` lists image message metadata and produces opaque
`attachment_id` values. `wx extract` resolves the original `.dat` file and
writes the decoded image.

Supported decoders:

- legacy single-byte XOR
- V1 fixed AES (`07 08 01 08 07`)
- V2 AES-128-ECB + XOR (`07 08 02 08 07`)

Linux V2 support reads the UIN from
`.xwechat/net/kvcomm/monitordata_<uin>_<id>`, derives the image AES key with
`md5(str(uin) + normalized_wxid)[:16]`, and uses `uin & 0xff` as the XOR key.
It verifies the candidate against V2 template ciphertexts. Process-memory
candidate scanning remains as a fallback and requires `CAP_SYS_PTRACE`, which
the launcher grants only to the short-lived sidecar.

An image cannot be extracted if the original `.dat` was never downloaded to
the local WeChat data tree. `attachments` may still list its message metadata.

## Sticker and emoticon behavior

There are three distinct data classes:

1. Unicode emoji in text messages are returned as message text.
2. Sticker messages are selectable with `history --type sticker`; their
   message record and metadata are readable.
3. Package/custom/favorite emoticon metadata is exposed by `wx emoticons`.

`wx emoticons` returns metadata from `emoticon/emoticon.db`:

- installed store packages and file counts
- recent-use keys
- favorite and custom emoticon MD5 identifiers
- non-store sticker URLs, captions and availability flags

Raw AES keys, authorization keys and binary payloads are deliberately omitted
from CLI output. Metadata does not imply that the asset body is downloaded;
WeChat downloads some stickers and images lazily.

Downloaded non-store sticker assets are cached as encrypted files under:

```text
business/emoticon/Persist/<prefix>/<md5>
business/emoticon/Thumb/<prefix>/<md5>.thumb
```

They are not plaintext image files. The current release exposes their metadata
but does not export or decrypt sticker bodies.

## Usage rules

- Use only on a WeChat account you own or are explicitly authorized to inspect.
- Keep WeChat data mounted read-only in the sidecar.
- Do not mount `/data/wechat` read-write into the wx-cli sidecar.
- Do not publish `all_keys.json`, `config.json`, decrypted caches or exports.
- Do not run multiple sidecars concurrently against the same state directory.
- Keep the WeChat image and runtime pinned until compatibility is retested.
- Back up the WeChat `config/` directory before changing container versions.
- Use `--json` for agent integration and `jq` to select only required fields.

## Troubleshooting

### WeChat process reports as not running

Linux process names may be `wechat` or `weixin`. Recent builds check both.
If a custom client name is used, set `wechat_process` in `config.json`.

### `/proc/<pid>/mem` permission denied

The sidecar must have:

```text
--pid=container:wechat-selkies
--cap-add=SYS_PTRACE
```

The host Yama `ptrace_scope` does not need to be disabled when the capability
and shared PID namespace are present.

### `wx init` cannot find the data directory

Remember that `config.json` is read inside the sidecar. Its path must be:

```text
/config/xwechat_files/<account>/db_storage
```

It must not contain the host prefix `/data/wechat/config/...`.

### `no such tokenizer: MMFtsTokenizer`

This is expected when using plain SQLite tools on WeChat's FTS database. Use
`wx search`; it reads the `*_content` shadow tables and does not require the
WeChat private tokenizer.

### Image extraction reports no V2 template

No suitable local image exists in `msg/attach`, or the local images use a
different format. Download an image in WeChat, then retry.

### Stale daemon

The launcher handles this automatically. For a manually started daemon:

```bash
sudo scripts/wx-linux-sidecar.sh daemon stop
```

## Upgrade and rollback

1. Build into `target/` without replacing `bin/wx`.
2. Save the current binary:

   ```bash
   cp bin/wx bin/wx.previous
   ```

3. Install the candidate binary.
4. Run `doctor`, `sessions`, `history --limit 2`, `search` and `emoticons`.
5. Roll back by restoring `bin/wx.previous`.

Never upgrade the WeChat image and wx-cli simultaneously during validation.
