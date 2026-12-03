use super::output::{emit_warnings, print_response, OutputOpts};
use super::transport;
use crate::ipc::Request;
use anyhow::Result;
use std::collections::HashMap;

fn state_file() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".wx-cli")
        .join("last_check.json")
}

/// 加载上次的 per-session 时间戳快照
/// 格式：{ "sessions": { "username": timestamp, ... } }
/// 旧格式（只有 timestamp 字段）直接丢弃，重新全量获取
pub(super) type SessionState = HashMap<String, i64>;
pub(super) type ShardState = HashMap<String, u64>;

pub(super) fn load_state() -> (Option<SessionState>, Option<ShardState>) {
    load_state_from(&state_file())
}

pub(super) fn load_state_from(
    path: &std::path::Path,
) -> (Option<SessionState>, Option<ShardState>) {
    let Ok(data) = std::fs::read_to_string(path) else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&data) else {
        return (None, None);
    };
    let map: Option<HashMap<String, i64>> = v
        .get("sessions")
        .and_then(|sessions| sessions.as_object())
        .map(|sessions| {
            sessions
                .iter()
                .filter_map(|(k, v)| v.as_i64().map(|ts| (k.clone(), ts)))
                .collect()
        });
    let shards: Option<HashMap<String, u64>> = v
        .get("shards")
        .and_then(|shards| shards.as_object())
        .map(|shards| {
            shards
                .iter()
                .filter_map(|(k, v)| v.as_u64().map(|mtime| (k.clone(), mtime)))
                .collect()
        });
    (map, shards)
}

pub(super) fn save_state(sessions: &SessionState, shards: &ShardState) -> Result<()> {
    save_state_to(&state_file(), sessions, shards)
}

pub(super) fn save_state_to(
    path: &std::path::Path,
    sessions: &SessionState,
    shards: &ShardState,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        path,
        serde_json::to_string(&serde_json::json!({
            "version": 2,
            "sessions": sessions,
            "shards": shards,
        }))?,
    )?;
    Ok(())
}

pub(super) fn update_state_from_response(
    data: &serde_json::Value,
    sessions: &mut SessionState,
    shards: &mut ShardState,
) {
    if let Some(obj) = data.get("new_state").and_then(|v| v.as_object()) {
        sessions.extend(
            obj.iter()
                .filter_map(|(k, v)| v.as_i64().map(|ts| (k.clone(), ts))),
        );
    }
    if let Some(obj) = data.get("new_shard_state").and_then(|v| v.as_object()) {
        shards.extend(
            obj.iter()
                .filter_map(|(k, v)| v.as_u64().map(|mtime| (k.clone(), mtime))),
        );
    }
}

pub fn cmd_new_messages(limit: usize, opts: OutputOpts) -> Result<()> {
    let (session_state, shard_state) = load_state();
    let (with_meta, debug_source) = opts.request_flags();
    let mut sessions = session_state.clone().unwrap_or_default();
    let mut shards = shard_state.clone().unwrap_or_default();
    let resp = transport::send(Request::NewMessages {
        state: session_state,
        shard_state,
        limit,
        with_meta,
        debug_source,
    })?;

    if resp.ok {
        update_state_from_response(&resp.data, &mut sessions, &mut shards);
        let _ = save_state(&sessions, &shards);
    }

    emit_warnings(&resp.data);
    print_response(&resp.data, &opts)
}
