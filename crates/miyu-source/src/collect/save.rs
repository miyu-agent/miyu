//! 边收边写盘（施工 DL-4 C2）：包文件最大 2 GiB（[`super::MOST_FILE`]），原来整个读进内存再写盘、解开。现在照一块一块写进
//! 文件，顺带算 SHA-256、数字节；超过上限的当场停下、删掉半截文件。小的 JSON 回应照旧整个读（[`super::Fetch::get`]）。

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::hex;

/// 一次读多少。
const CHUNK: usize = 64 << 10;

/// 写进磁盘的一个文件：SHA-256（小写十六进制，同索引的 `sha256`）、字节数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// SHA-256。
    pub sha256: String,
    /// 字节数。
    pub size: u64,
}

/// 把 `from` 读完写进新文件 `to`，最多 `limit` 字节，交回哈希和大小。
///
/// # Errors
///
/// 读不了、写不进、超过 `limit`：英文一句；半截文件删掉（删不掉的照样报原来的错）。
pub fn save(from: &mut dyn Read, limit: u64, to: &Path) -> Result<Saved, String> {
    let saved = File::create(to)
        .map_err(|error| format!("{}: {error}", to.display()))
        .and_then(|mut file| pump(from, limit, &mut file));
    if saved.is_err() {
        // 半截文件没用了；删不掉的不另报，原来的错更要紧。
        drop(std::fs::remove_file(to));
    }
    saved
}

/// 磁盘上已有的文件 `file` 的哈希、大小（自建软件源从文件夹收、收录程序自己的标识）：边读边算，超过 `limit` 的不收。
///
/// # Errors
///
/// 打不开、读不了、超过 `limit`：英文一句。
pub fn hash_file(file: &Path, limit: u64) -> Result<Saved, String> {
    let mut from = File::open(file).map_err(|error| error.to_string())?;
    pump(&mut from, limit, &mut std::io::sink())
}

/// 把 `from` 读完写进 `out`，边写边算。
fn pump(from: &mut dyn Read, limit: u64, out: &mut dyn Write) -> Result<Saved, String> {
    let mut hasher = Sha256::new();
    let mut size: u64 = 0;
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        let n = from.read(&mut chunk).map_err(|error| error.to_string())?;
        if n == 0 {
            break;
        }
        size = size.saturating_add(n as u64);
        if size > limit {
            return Err(format!("over {limit} bytes"));
        }
        hasher.update(&chunk[..n]);
        out.write_all(&chunk[..n])
            .map_err(|error| error.to_string())?;
    }
    out.flush().map_err(|error| error.to_string())?;
    Ok(Saved {
        sha256: hex(&hasher.finalize()),
        size,
    })
}

#[cfg(test)]
mod tests;
