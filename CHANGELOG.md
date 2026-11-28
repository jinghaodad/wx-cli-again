# Changelog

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
