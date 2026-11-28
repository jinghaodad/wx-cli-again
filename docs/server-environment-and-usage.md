# 服务器环境、存储与使用规范

记录日期：2026-11-28  
适用环境：项目内网 Linux 服务器与 `wechat-selkies` Docker 镜像

## 1. 系统组成

```text
当前 Mac / 局域网浏览器
        │ HTTPS :3001
        ▼
WeChat Selkies 容器
  ├── 官方 Linux 微信 4.1.1.8
  ├── Xvfb / Openbox / nginx / Selkies
  └── /config/xwechat_files/<account>/db_storage
                │
                │ 共享 PID namespace + 只读挂载
                ▼
wx-cli sidecar（按命令一次性启动）
  ├── wx 0.7.1
  ├── wx-daemon
  ├── 读取 /proc/<wechat-pid>/mem
  ├── SQLCipher 只读查询
  └── /wx-runtime/.wx-cli 持久状态

宿主机本地磁盘
  ├── /data/wechat          微信客户端与账号数据
  └── /data/wx-cli-again    项目源码、工具链、二进制、运行状态与导出
```

## 2. 服务器基础环境

| 项目 | 当前值 |
| --- | --- |
| 服务器 | `192.168.0.109` |
| 系统 | Ubuntu 24.04.5 LTS |
| 架构 | x86_64 |
| Docker Engine | 29.10.1 |
| Docker Compose | v5.8.0 |
| 数据盘 | `/data`，与系统盘同一逻辑卷 |
| 浏览器入口 | `https://192.168.0.109:3001` |

Docker 和 Compose 在本次会话前已经安装。当前登录用户没有被有效识别为
`docker` 组成员，因此项目脚本使用 `sudo docker` 操作容器。

微信网页端当前未配置 Selkies 用户名/密码校验，仅适用于受控内网。HTTPS
使用镜像生成的自签证书。

## 3. 本次安装的组件

### 3.1 系统构建依赖

本次通过 APT 安装：

```text
build-essential
  ├── gcc 13.3.0
  ├── g++ 13.3.0
  ├── make 4.3
  └── binutils 2.42
pkg-config 1.8.1
cmake 3.28.3
```

`perl 5.38.2` 和 `curl 8.5.0` 已存在，APT 确认它们为最新版本。

这些依赖用于编译 `wx-cli` 内嵌的 SQLCipher 和 vendored OpenSSL。服务器没有
安装系统级 SQLCipher 包。

### 3.2 项目专属 Rust 工具链

工具链安装在项目目录内，不依赖系统级 Rust：

```text
/data/wx-cli-again/.rustup
/data/wx-cli-again/.cargo
```

版本：

```text
rustc 1.100.1
cargo 1.100.1
rustfmt
clippy
x86_64-pc-windows-msvc target
```

Windows MSVC target 已安装，但服务器没有微软 `lib.exe`，因此只尝试了 Linux
原生构建和测试。Windows 交叉 `cargo check` 的失败原因是构建环境不完整，不是
Rust 源码编译错误。

### 3.3 微信运行环境

```text
镜像：
seansuny/wechat-selkies:4.1.1.8

摘要：
sha256:5042f40059aacd92886d5f127f10124a03a3a18e98c2ca9c3dcd6a8fcf0d424c

容器：
wechat-selkies

微信版本：
4.1.1.8
```

镜像固定到 `4.1.1.8` 和 manifest digest，Compose 使用
`pull_policy: never`，避免无意升级。

### 3.4 wx-cli-again

```text
项目版本：0.7.1
源码目录：/data/wx-cli-again
可执行文件：/data/wx-cli-again/bin/wx
```

已实现或验证：

- SQLCipher 密钥读取
- 会话、历史、搜索、未读、联系人、群成员、收藏、朋友圈、公众号文章
- Markdown / TXT / JSON / YAML 导出
- Linux V2 图片解密和原文件导出
- 表情元数据查询
- Linux Docker sidecar 启动器
- Linux `wechat` / `weixin` 进程识别

当前限制：

- 表情包元数据可读，表情资源本体仍未解密导出
- 图片解密结果可能是 `hevc/wxgf`，需要支持 HEVC 的查看器进一步转换
- 微信未下载到本地的图片或表情资源无法离线导出

### 3.5 已有但本次使用的工具

以下工具在服务器上已存在，本项目直接使用：

```text
git
jq
python3
openssl
curl
```

## 4. 本地存储

微信与 wx-cli 使用完全独立的目录：

```text
/data/wechat/
├── config/                        微信登录状态和账号数据
│   └── xwechat_files/<account>/
│       ├── db_storage/            SQLCipher 数据库
│       ├── msg/attach/            聊天附件
│       ├── business/emoticon/     表情缓存
│       └── ...
├── artifacts/                     Docker 镜像离线备份
├── backups/                       后续微信数据备份
├── build/                         可行性评估等文档
└── docker-compose.yml

/data/wx-cli-again/
├── src/                           项目源码
├── docs/                          架构、使用和验证文档
├── scripts/wx-linux-sidecar.sh    唯一推荐启动入口
├── bin/wx                         release 二进制
├── exports/                       显式导出目录
├── target/                        Rust 构建产物
├── .cargo/ .rustup/               项目专属工具链
└── runtime/wx-cli/
    └── .wx-cli/
        ├── config.json             sidecar 内 DB 路径
        ├── all_keys.json           SQLCipher raw keys
        ├── cache/                  daemon 解密缓存
        ├── shard-meta.json         分片元数据
        └── daemon.log              daemon 日志
```

禁止把 `runtime/`、密钥、解密缓存、聊天导出复制进 `/data/wechat`，也不要提交到
Git。

## 5. 权限规范

```text
runtime/wx-cli/.wx-cli       0700
cache/                       0700
config.json                  0600
all_keys.json                0600
shard-meta.json              0600
daemon.log                   0600
cache/*.db                   0600
exports/                     0750
```

启动器会在运行前后收紧这些权限。导出文件由 root 创建，默认不可被其他用户读取。

## 6. 初始化

前置条件：

- `wechat-selkies` 正在运行并已登录
- `/data/wechat/config` 下只有一个 `<account>/db_storage`
- sidecar 获得 `CAP_SYS_PTRACE`

执行：

```bash
cd /data/wx-cli-again
sudo scripts/wx-linux-sidecar.sh init
sudo scripts/wx-linux-sidecar.sh doctor --json
```

当前验证结果：

```text
微信进程：PID 433
数据库密钥：15 个
关键分片：缺失 0 个
SQLCipher：session.db 可在线打开
message_fts：密钥已配置
```

## 7. 日常使用

所有 wx 命令都通过 sidecar 启动器执行：

```bash
cd /data/wx-cli-again
```

### 健康检查

```bash
sudo scripts/wx-linux-sidecar.sh doctor --json
```

### 会话和未读

```bash
sudo scripts/wx-linux-sidecar.sh sessions --json
sudo scripts/wx-linux-sidecar.sh unread --json
```

### 历史消息

```bash
sudo scripts/wx-linux-sidecar.sh history "<会话名或 wxid>" -n 50 --json
sudo scripts/wx-linux-sidecar.sh history "<群聊>" --since 2026-01-01 --json
sudo scripts/wx-linux-sidecar.sh history "<群聊>" --type sticker --json
```

### 搜索

```bash
sudo scripts/wx-linux-sidecar.sh search "关键词" -n 20 --json
sudo scripts/wx-linux-sidecar.sh search "关键词" --in "<会话>" --json
```

### 联系人、群和统计

```bash
sudo scripts/wx-linux-sidecar.sh contacts --json
sudo scripts/wx-linux-sidecar.sh members "<群聊>" --json
sudo scripts/wx-linux-sidecar.sh stats "<会话>" --json
```

### 表情元数据

```bash
sudo scripts/wx-linux-sidecar.sh emoticons --json
sudo scripts/wx-linux-sidecar.sh emoticons -n 100 --json
```

当前可读取：

- 收藏表情 MD5
- 自定义表情 MD5
- 最近使用键
- 表情包及文件数量
- 非商店表情的 CDN、外部和加密 URL 元数据

不会输出原始 AES key、auth key 或表情二进制资源。

### 图片附件

```bash
sudo scripts/wx-linux-sidecar.sh attachments "<会话>" -n 20 --json
```

取得 `attachment_id` 后：

```bash
sudo scripts/wx-linux-sidecar.sh extract "<attachment_id>" \
  --output /exports/photo.hevc --overwrite --json
```

宿主机输出路径：

```text
/data/wx-cli-again/exports/photo.hevc
```

图片格式以 `extract` 返回的 `format` 为准，可能是：

```text
jpg / png / gif / webp / hevc
```

### 导出聊天记录

```bash
sudo scripts/wx-linux-sidecar.sh export "<会话>" \
  --format json --output /exports/chat.json
```

宿主机位置：

```text
/data/wx-cli-again/exports/chat.json
```

## 8. 容器与浏览器操作

微信容器：

```bash
cd /data/wechat
sudo docker compose ps
sudo docker compose logs --tail 100 wechat-selkies
sudo docker compose restart wechat-selkies
sudo docker compose up -d
sudo docker compose down
```

浏览器：

```text
https://192.168.0.109:3001
```

使用的是自签证书，浏览器需要信任或继续访问。网页端当前没有额外 Basic Auth。

## 9. 构建与升级

```bash
cd /data/wx-cli-again
export RUSTUP_HOME=/data/wx-cli-again/.rustup
export CARGO_HOME=/data/wx-cli-again/.cargo
export PATH="$CARGO_HOME/bin:$PATH"

cp bin/wx bin/wx.previous
cargo --config 'source.crates-io.replace-with="rsproxy-sparse"' \
      --config 'source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"' \
      test
cargo --config 'source.crates-io.replace-with="rsproxy-sparse"' \
      --config 'source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"' \
      build --release
install -m 0755 target/release/wx bin/wx
```

升级后至少验证：

```bash
bin/wx --version
sudo scripts/wx-linux-sidecar.sh doctor --json
sudo scripts/wx-linux-sidecar.sh sessions --json
sudo scripts/wx-linux-sidecar.sh history "<会话>" -n 2 --json
sudo scripts/wx-linux-sidecar.sh emoticons --json
```

微信镜像和 wx-cli 不要同时升级。微信镜像回滚保留在：

```text
/data/wechat/artifacts/wechat-selkies-4.1.1.8-amd64.tar.gz
```

## 10. 安全与使用边界

- 只处理自己拥有或明确获授权的微信账号。
- 微信数据在 sidecar 中只读挂载。
- sidecar 使用 `--network none`。
- `CAP_SYS_PTRACE` 只授予短生命周期 sidecar。
- `all_keys.json`、缓存和导出不得提交、上传或公开。
- 不并发运行多个 sidecar 操作同一运行目录。
- 版本升级前备份 `/data/wechat/config`。
