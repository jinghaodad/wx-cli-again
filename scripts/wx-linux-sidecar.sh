#!/usr/bin/env bash
set -euo pipefail

ROOT="${WX_CLI_ROOT:-/data/wx-cli-again}"
STATE_DIR="${WX_CLI_STATE_DIR:-$ROOT/runtime/wx-cli}"
EXPORT_DIR="${WX_CLI_EXPORT_DIR:-$ROOT/exports}"
WECHAT_CONTAINER="${WECHAT_CONTAINER:-wechat-selkies}"
WECHAT_CONFIG_DIR="${WECHAT_CONFIG_DIR:-/data/wechat/config}"
WECHAT_IMAGE="${WECHAT_IMAGE:-seansuny/wechat-selkies:4.1.1.8@sha256:5042f40059aacd92886d5f127f10124a03a3a18e98c2ca9c3dcd6a8fcf0d424c}"
WX_BIN="$ROOT/bin/wx"

usage() {
    cat <<'EOF'
用法:
  sudo scripts/wx-linux-sidecar.sh <wx 命令> [参数...]

示例:
  sudo scripts/wx-linux-sidecar.sh init
  sudo scripts/wx-linux-sidecar.sh doctor --json
  sudo scripts/wx-linux-sidecar.sh sessions --json
  sudo scripts/wx-linux-sidecar.sh emoticons --json
  sudo scripts/wx-linux-sidecar.sh history "<会话>" -n 20 --json

导出文件请写到 sidecar 内的 /exports，例如:
  --output /exports/chat.json
EOF
}

if [[ $# -eq 0 || "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
    usage
    exit 0
fi

if [[ ! -x "$WX_BIN" ]]; then
    echo "wx 二进制不存在或不可执行: $WX_BIN" >&2
    exit 1
fi

DOCKER=(docker)
if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
    DOCKER=(sudo docker)
    SUDO=(sudo)
else
    SUDO=()
fi

if ! "${DOCKER[@]}" inspect -f '{{.State.Running}}' "$WECHAT_CONTAINER" 2>/dev/null | grep -qx true; then
    echo "微信容器未运行: $WECHAT_CONTAINER" >&2
    exit 1
fi

"${SUDO[@]}" install -d -o 0 -g 0 -m 0700 "$STATE_DIR" "$STATE_DIR/.wx-cli"
"${SUDO[@]}" install -d -o 0 -g 0 -m 0750 "$EXPORT_DIR"
for sensitive_file in \
    "$STATE_DIR/.wx-cli/config.json" \
    "$STATE_DIR/.wx-cli/all_keys.json" \
    "$STATE_DIR/.wx-cli/shard-meta.json" \
    "$STATE_DIR/.wx-cli/daemon.log"; do
    if [[ -f "$sensitive_file" ]]; then
        "${SUDO[@]}" chmod 0600 "$sensitive_file"
    fi
done
"${SUDO[@]}" chmod 0700 "$STATE_DIR/.wx-cli/cache" 2>/dev/null || true
"${SUDO[@]}" find "$STATE_DIR/.wx-cli/cache" -type f -exec chmod 0600 {} + 2>/dev/null || true

mapfile -t db_dirs < <(find "$WECHAT_CONFIG_DIR/xwechat_files" -type d -name db_storage -print 2>/dev/null)
if [[ ${#db_dirs[@]} -ne 1 ]]; then
    echo "需要且只能有一个已登录微信账号，当前 db_storage 数量: ${#db_dirs[@]}" >&2
    exit 1
fi

host_db_dir="${db_dirs[0]}"
container_db_dir="${host_db_dir/"$WECHAT_CONFIG_DIR"/"/config"}"
config_tmp="$(mktemp)"
printf '{\n  "db_dir": "%s",\n  "keys_file": "all_keys.json",\n  "decrypted_dir": "decrypted",\n  "wechat_process": "wechat"\n}\n' \
    "$container_db_dir" >"$config_tmp"
"${SUDO[@]}" install -o root -g root -m 0600 "$config_tmp" "$STATE_DIR/.wx-cli/config.json"
rm -f "$config_tmp"

container_name="wx-cli-sidecar-$$"
"${DOCKER[@]}" run --rm \
    --name "$container_name" \
    --pid="container:$WECHAT_CONTAINER" \
    --cap-add=SYS_PTRACE \
    --network none \
    --pull never \
    --user 0:0 \
    -e HOME=/wx-runtime \
    -e TZ="${TZ:-Asia/Shanghai}" \
    -v "$ROOT/bin:/opt/wx/bin:ro" \
    -v "$STATE_DIR:/wx-runtime" \
    -v "$WECHAT_CONFIG_DIR:/config:ro" \
    -v "$EXPORT_DIR:/exports" \
    --entrypoint /bin/bash \
    "$WECHAT_IMAGE" \
    -lc '
        export PATH=/opt/wx/bin:$PATH
        cd /wx-runtime
        wx "$@"
        rc=$?
        wx daemon stop >/dev/null 2>&1 || true
        exit "$rc"
    ' wx-cli-sidecar "$@"

for sensitive_file in \
    "$STATE_DIR/.wx-cli/config.json" \
    "$STATE_DIR/.wx-cli/all_keys.json" \
    "$STATE_DIR/.wx-cli/shard-meta.json" \
    "$STATE_DIR/.wx-cli/daemon.log"; do
    if [[ -f "$sensitive_file" ]]; then
        "${SUDO[@]}" chmod 0600 "$sensitive_file"
    fi
done
"${SUDO[@]}" chmod 0700 "$STATE_DIR/.wx-cli/cache" 2>/dev/null || true
"${SUDO[@]}" find "$STATE_DIR/.wx-cli/cache" -type f -exec chmod 0600 {} + 2>/dev/null || true
