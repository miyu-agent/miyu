//! 一行只读开头一截（施工 AUD-9，审计 M-14）：搜的那一套库一行整行放进缓冲，按倍数扩大，不设上限；一份 512 MB 没有换行的
//! 文件，核心要多占 1.28 GB。ripgrep 也是这样（作者说过：一行 5 GB 就要把 5 GB 读进内存，
//! <https://github.com/BurntSushi/ripgrep/discussions/2695>）；它的 `--max-columns` 只管印出来的多长，不管读进来多少。库自己的
//! `heap_limit` 超了是整个文件报错，搜不到前面那一截。这里在交给库之前把每一行截到 [`LINE_BYTES`]：多的那截读过就扔，
//! 换行照留，行号不变；前面那一截里的匹配照样找得到，后面的找不到。缓冲最多一行这么长，和整行多长无关。
//!
//! 截在解码以后：带 BOM 的 UTF-16 先照库的同一套解成 UTF-8 再截，截不坏两个字节一个字的对齐。扔掉的那截里有 NUL 的，照留一个
//! NUL，库照旧当二进制停下，和不截时一样跳过这个文件。

use std::io::{self, Read};

use encoding_rs_io::{DecodeReaderBytes, DecodeReaderBytesBuilder};

/// 一行最多读进来多少字节：1 MiB。给她看的一行只有开头 500 个字（`grep.rs` 的 `LINE_CHARS`），可只列文件、数个数要知道
/// 整行里有没有：常见的压缩过的 JS 一行几十到几百 KB，留 1 MiB 都搜得全；再长的（导出成一行的 JSON、日志）只搜开头
/// 1 MiB。缓冲照倍数扩大，一次搜最多多占两三 MiB。
pub(crate) const LINE_BYTES: usize = 1 << 20;

/// 打开的文件先照 BOM 解码，再一行截到 `most` 个字节。搜的那一套库要照 `bom_sniffing(false)` 造，不再解一遍。
pub(super) fn clipped<R: Read>(file: R, most: usize) -> Clip<DecodeReaderBytes<R, Vec<u8>>> {
    let decoded = DecodeReaderBytesBuilder::new()
        .utf8_passthru(true)
        .strip_bom(true)
        .bom_override(true)
        .bom_sniffing(true)
        .build(file);
    Clip::new(decoded, most)
}

/// 一行只交开头 `most` 个字节的读法。
pub(super) struct Clip<R> {
    inner: R,
    most: usize,
    /// 这一行已经交出去几个字节；到了 `most` 就是在扔这一行剩下的。
    run: usize,
}

impl<R: Read> Clip<R> {
    /// 从 `inner` 读，一行最多交 `most` 个字节（至少 1）。
    pub(super) fn new(inner: R, most: usize) -> Clip<R> {
        Clip {
            inner,
            most: most.max(1),
            run: 0,
        }
    }

    /// 把 `buf` 里刚读到的 `n` 个字节就地挤成要交出去的，交回留下几个。
    fn squeeze(&mut self, buf: &mut [u8], n: usize) -> usize {
        let mut read = 0;
        let mut kept = 0;
        while read < n {
            if self.run < self.most {
                // 还没到上限：到换行或者到上限为止照留。
                let take = (self.most - self.run).min(n - read);
                let end = match memchr::memchr(b'\n', &buf[read..read + take]) {
                    Some(at) => {
                        self.run = 0;
                        read + at + 1
                    }
                    None => {
                        self.run += take;
                        read + take
                    }
                };
                buf.copy_within(read..end, kept);
                kept += end - read;
                read = end;
            } else {
                // 到了上限：扔到换行为止，换行照留；扔的里面有 NUL 的留一个，库照旧当二进制。
                match memchr::memchr2(b'\n', 0, &buf[read..n]) {
                    Some(at) => {
                        let byte = buf[read + at];
                        buf[kept] = byte;
                        kept += 1;
                        read += at + 1;
                        if byte == b'\n' {
                            self.run = 0;
                        }
                    }
                    None => read = n,
                }
            }
        }
        kept
    }
}

impl<R: Read> Read for Clip<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let n = self.inner.read(buf)?;
            if n == 0 {
                return Ok(0);
            }
            let kept = self.squeeze(buf, n);
            // 一整块都扔了：接着读，交 0 就成了读完了。
            if kept > 0 {
                return Ok(kept);
            }
        }
    }
}

#[cfg(test)]
mod tests;
