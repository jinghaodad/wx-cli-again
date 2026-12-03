use super::output::{emit_warnings, print_response, OutputOpts};
use super::transport;
use crate::config;
use crate::ipc::{MessageSyncState, Request};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

fn default_state_path() -> PathBuf {
    config::cli_dir().join("message_sync_state.json")
}

fn load_state(path: &Path) -> Result<Option<MessageSyncState>> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("读取 message-sync 状态失败: {}", path.display()))?;
    let state = serde_json::from_str(&text)
        .with_context(|| format!("解析 message-sync 状态失败: {}", path.display()))?;
    Ok(Some(state))
}

fn save_state(path: &Path, state: &MessageSyncState) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec_pretty(state)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_message_sync(
    state_path: Option<String>,
    chats: Vec<String>,
    filter: Vec<String>,
    limit: usize,
    overlap_seconds: u64,
    include_recent: bool,
    audit: bool,
    opts: OutputOpts,
) -> Result<()> {
    let path = state_path
        .map(PathBuf::from)
        .unwrap_or_else(default_state_path);
    let state = load_state(&path)?;
    let (with_meta, debug_source) = opts.request_flags();

    let resp = transport::send(Request::MessageSync {
        state,
        chats,
        filter,
        limit,
        overlap_seconds,
        include_recent,
        audit,
        with_meta,
        debug_source,
    })?;

    if resp.ok {
        if let Some(next_state) = resp.data.get("new_state").cloned() {
            let state: MessageSyncState =
                serde_json::from_value(next_state).context("解析 daemon 返回的 message-sync 状态")?;
            save_state(&path, &state)?;
        }
    }

    emit_warnings(&resp.data);
    let mut printable = resp.data.clone();
    if let Some(obj) = printable.as_object_mut() {
        obj.remove("new_state");
        obj.insert(
            "state_file".into(),
            serde_json::Value::String(path.display().to_string()),
        );
    }
    print_response(&printable, &opts)
}
