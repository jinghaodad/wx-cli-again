//! Linux V2 image AES key extraction.
//!
//! WeChat Linux keeps the 16/32 byte image key in the `wechat` process memory.
//! Scan writable `/proc/<pid>/mem` regions for alphanumeric candidates and
//! validate each candidate against V2 template ciphertext blocks.

use anyhow::{bail, Context, Result};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::config;

use super::{
    attach_root_for_db_dir, configured_db_dir_for_wxid, derive_xor_key_from_v2_dat,
    find_v2_template_ciphertexts, scan_candidate_buffer, ImageKeyMaterial, ImageKeyProvider,
};

const CHUNK_SIZE: usize = 2 * 1024 * 1024;

pub struct LinuxImageKeyProvider {
    configured_db_dir: Result<PathBuf, String>,
    cache: Mutex<HashMap<String, ImageKeyMaterial>>,
}

impl LinuxImageKeyProvider {
    pub fn from_current_config() -> Self {
        let configured_db_dir = config::load_config()
            .map(|cfg| cfg.db_dir)
            .map_err(|err| err.to_string());
        Self {
            configured_db_dir,
            cache: Mutex::new(HashMap::new()),
        }
    }
}

impl ImageKeyProvider for LinuxImageKeyProvider {
    fn get_key(&self, wxid: &str) -> Result<ImageKeyMaterial> {
        let cache_key = wxid.trim().to_string();
        if let Some(found) = self.cache.lock().unwrap().get(&cache_key).copied() {
            return Ok(found);
        }

        let configured_db_dir = self
            .configured_db_dir
            .as_ref()
            .map_err(|err| anyhow::anyhow!("读取 config.db_dir 失败: {}", err))?;
        let db_dir = configured_db_dir_for_wxid(configured_db_dir, wxid);
        let attach_dir = attach_root_for_db_dir(&db_dir);
        let key = derive_key_for_paths(&attach_dir)?;
        self.cache.lock().unwrap().insert(cache_key, key);
        Ok(key)
    }
}

fn derive_key_for_paths(attach_dir: &Path) -> Result<ImageKeyMaterial> {
    let templates = find_v2_template_ciphertexts(attach_dir, 3, 64)?;
    if templates.is_empty() {
        bail!("在 {} 下找不到 V2 模板文件", attach_dir.display());
    }
    let xor_key = derive_xor_key_from_v2_dat(attach_dir, 10, 3)?
        .map(|(key, _, _)| key)
        .unwrap_or(0x88);

    let pid = find_wechat_pid().context("找不到 wechat/weixin 进程，请确认微信正在运行")?;
    let aes_key = scan_process_memory(pid, &templates)
        .with_context(|| format!("扫描 Linux 微信进程 {} 的内存失败", pid))?;

    Ok(ImageKeyMaterial { aes_key, xor_key })
}

fn find_wechat_pid() -> Option<u32> {
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.chars().all(|ch| ch.is_ascii_digit()) {
            continue;
        }
        let comm_path = format!("/proc/{}/comm", name);
        let Ok(comm) = std::fs::read_to_string(comm_path) else {
            continue;
        };
        let comm = comm.trim().to_lowercase();
        if comm == "wechat" || comm == "weixin" {
            if let Ok(pid) = name.parse::<u32>() {
                return Some(pid);
            }
        }
    }
    None
}

fn scan_process_memory(pid: u32, templates: &[[u8; 16]]) -> Result<[u8; 16]> {
    let maps_path = format!("/proc/{pid}/maps");
    let maps =
        std::fs::read_to_string(&maps_path).with_context(|| format!("读取 {} 失败", maps_path))?;
    let mut memory = File::open(format!("/proc/{pid}/mem"))
        .with_context(|| format!("打开 /proc/{pid}/mem 失败，请授予 CAP_SYS_PTRACE"))?;
    let mut seen = HashSet::<[u8; 16]>::new();

    for line in maps.lines() {
        let mut fields = line.split_whitespace();
        let Some(range) = fields.next() else {
            continue;
        };
        let Some(perms) = fields.next() else {
            continue;
        };
        if !perms.starts_with("rw") {
            continue;
        }
        let Some((start, end)) = range.split_once('-') else {
            continue;
        };
        let (Ok(start), Ok(end)) = (u64::from_str_radix(start, 16), u64::from_str_radix(end, 16))
        else {
            continue;
        };
        let size = end.saturating_sub(start);
        if size == 0 {
            continue;
        }
        if let Some(key) = scan_region(&mut memory, start, size as usize, templates, &mut seen)? {
            return Ok(key);
        }
    }

    bail!("Linux 微信进程内存里没有找到可验证的 V2 AES key")
}

fn scan_region(
    memory: &mut File,
    base: u64,
    size: usize,
    templates: &[[u8; 16]],
    seen: &mut HashSet<[u8; 16]>,
) -> Result<Option<[u8; 16]>> {
    const OVERLAP: usize = 31;
    let mut offset = 0usize;
    while offset < size {
        let chunk_size = (size - offset).min(CHUNK_SIZE);
        if memory.seek(SeekFrom::Start(base + offset as u64)).is_err() {
            break;
        }
        let mut buffer = vec![0u8; chunk_size];
        match memory.read(&mut buffer) {
            Ok(bytes_read) if bytes_read > 0 => {
                buffer.truncate(bytes_read);
                if let Some(key) = scan_candidate_buffer(&buffer, templates, seen) {
                    return Ok(Some(key));
                }
            }
            _ => {}
        }
        offset += if chunk_size > OVERLAP {
            chunk_size - OVERLAP
        } else {
            chunk_size
        };
    }
    Ok(None)
}
