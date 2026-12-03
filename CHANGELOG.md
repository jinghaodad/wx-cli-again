# Changelog

## Unreleased

### Added

- `wx message-sync` with per-chat `(create_time, local_id)` cursors, stable
  message IDs, direct message-table reads, overlap reconciliation and periodic
  full-shard audits.
- Friend and group catalog discovery from contacts, group metadata, sessions
  and explicit chat filters.
- `catalog_changes`, completeness, unmapped-table and unknown-shard metadata for
  reliable downstream consumption.
- Reliability design, migration notes and validation evidence for the new
  synchronization interface.

## 0.7.1 - 2026-11-28

### Fixed

- Linux image-key derivation now reads the UIN from WeChat's
  `.xwechat/net/kvcomm/monitordata_<uin>_<id>` file and applies the same
  `md5(UIN + normalized_wxid)[:16]` AES-key rule as macOS.
- Linux XOR keys now use `UIN & 0xff`, fixing V2 extraction for HEVC/wxgf
  images whose tail does not use a JPEG-derived XOR vote.
- Added a complete server environment, component inventory, local-storage and
  command reference for the deployed Linux sidecar.

## 0.7.0 - 2026-11-28

### Added

- Linux V2 image key extraction from the `wechat`/`weixin` process memory with
  V2 template validation.
- `wx emoticons` for installed package, recent-use, favorite, custom and
  non-store emoticon metadata.
- Linux Docker sidecar launcher with read-only WeChat mounts, shared PID
  namespace, `CAP_SYS_PTRACE`, separated persistent state, and explicit export
  directory.
- Headless Linux architecture, storage, usage, security and troubleshooting
  documentation.

### Fixed

- `wx doctor` now recognizes Linux `wechat` and `weixin` process names.
- Unix CLI state and raw-key files are created with a restrictive umask.
- Existing sidecar state files are tightened by the launcher.
