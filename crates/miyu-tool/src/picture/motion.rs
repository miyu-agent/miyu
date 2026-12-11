//! 动图、视频（施工 P-19，`internal/blueprint/personas.md`「主题色、背景图」）：照文件头认，不解码。人格的背景图收它们；
//! `blob.put`、分块上传存动图时不缩（[`crate::attachment::fit`]：缩了只剩第一帧）。

/// 是不是动图：GIF 有两帧以上，WebP 的 `VP8X` 带动画位，PNG 在 `IDAT` 以前有 `acTL`（APNG）。别的、截断的不算。
#[must_use]
pub fn animated(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return gif_frames(bytes) >= 2;
    }
    if bytes.len() > 20 && bytes.starts_with(b"RIFF") && &bytes[8..16] == b"WEBPVP8X" {
        return bytes[20] & 0x02 != 0;
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return png_actl(bytes);
    }
    false
}

/// 是哪种视频：MP4（第 4 到 8 个字节是 `ftyp`）、WebM（EBML 头里的 `DocType` 是 `webm`）。别的是空的。
#[must_use]
pub fn video(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        return Some("video/mp4");
    }
    if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) && doc_type(bytes) == Some(&b"webm"[..]) {
        return Some("video/webm");
    }
    None
}

/// EBML 头里 `DocType`（`0x4282`）的值：只看前 64 个字节。
fn doc_type(bytes: &[u8]) -> Option<&[u8]> {
    let head = &bytes[..bytes.len().min(64)];
    let at = head.windows(2).position(|pair| pair == [0x42, 0x82])? + 2;
    let first = *head.get(at)?;
    let width = usize::try_from(first.leading_zeros()).ok()? + 1;
    if width > 8 {
        return None;
    }
    let mut size = usize::from(first & (0xFF >> width));
    for byte in head.get(at + 1..at + width)? {
        size = (size << 8) | usize::from(*byte);
    }
    head.get(at + width..at + width + size)
}

/// GIF 里有几帧（数到 2 就停）：照块走，跳过颜色表、扩展和图像数据的一段段。
fn gif_frames(bytes: &[u8]) -> usize {
    let Some(&flags) = bytes.get(10) else {
        return 0;
    };
    let mut at = 13 + table(flags);
    let mut frames = 0;
    while let Some(&block) = bytes.get(at) {
        match block {
            0x2C => {
                let Some(&flags) = bytes.get(at + 9) else {
                    return frames;
                };
                // 描述 10 个字节、局部颜色表、LZW 的最小码长 1 个字节，再是一段段的数据。
                let Some(next) = sub_blocks(bytes, at + 10 + table(flags) + 1) else {
                    return frames;
                };
                frames += 1;
                if frames >= 2 {
                    return frames;
                }
                at = next;
            }
            0x21 => match sub_blocks(bytes, at + 2) {
                Some(next) => at = next,
                None => return frames,
            },
            _ => return frames,
        }
    }
    frames
}

/// 带颜色表的（最高位）有多少字节：3 × 2^(低三位 + 1)。
fn table(flags: u8) -> usize {
    if flags & 0x80 == 0 {
        0
    } else {
        3 << ((flags & 0x07) + 1)
    }
}

/// 从 `at` 起的一段段（长度一个字节、0 收尾）以后的位置；截断的是空的。
fn sub_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let size = usize::from(*bytes.get(at)?);
        at += 1;
        if size == 0 {
            return Some(at);
        }
        at += size;
    }
}

/// PNG 在 `IDAT` 以前有没有 `acTL`。
fn png_actl(bytes: &[u8]) -> bool {
    let mut at = 8;
    while let (Some(size), Some(kind)) = (bytes.get(at..at + 4), bytes.get(at + 4..at + 8)) {
        match kind {
            b"acTL" => return true,
            b"IDAT" | b"IEND" => return false,
            _ => {}
        }
        let size = u32::from_be_bytes([size[0], size[1], size[2], size[3]]);
        let Ok(size) = usize::try_from(size) else {
            return false;
        };
        at += 12 + size;
    }
    false
}

#[cfg(test)]
mod tests;
