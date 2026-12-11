//! 测试用的动图、视频的样本（施工 P-19）：只拼认格式、量宽高要看的那几段，不是播得出来的文件。`miyu-tool` 自己的测试和
//! 协议端点的测试（`testkit` 开关）共用。

/// 一张 `width` × `height`、`frames` 帧的 GIF；`pad` 个字节放进一段注释，凑大小（读的时候要跳过它）。
///
/// # Panics
///
/// 长度放不进头里那一格的时候（样本都很小，不会）。
#[must_use]
pub fn gif(width: u16, height: u16, frames: usize, pad: usize) -> Vec<u8> {
    let mut bytes = b"GIF89a".to_vec();
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&[0, 0, 0]);
    // 注释扩展：一段段最长 255 个字节，0 收尾。
    bytes.extend_from_slice(&[0x21, 0xFE]);
    let mut left = pad;
    while left > 0 {
        let n = left.min(255);
        bytes.push(u8::try_from(n).expect("不超过 255"));
        bytes.resize(bytes.len() + n, b'x');
        left -= n;
    }
    bytes.push(0);
    for _ in 0..frames {
        bytes.push(0x2C);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&[0, 2, 2, 0x44, 0x01, 0]);
    }
    bytes.push(0x3B);
    bytes
}

/// 一段 PNG 的块：长度、类型、内容、校验（校验不算，填 0）。
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(data.len())
        .expect("小")
        .to_be_bytes()
        .to_vec();
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes
}

/// 一张 `width` × `height` 的 PNG；`animated` 的在 `IDAT` 前面多一段 `acTL`（APNG）。
///
/// # Panics
///
/// 长度放不进头里那一格的时候（样本都很小，不会）。
#[must_use]
pub fn png(width: u32, height: u32, animated: bool) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes.extend(chunk(b"IHDR", &header));
    if animated {
        bytes.extend(chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]));
    }
    bytes.extend(chunk(b"IDAT", &[0; 8]));
    bytes.extend(chunk(b"IEND", &[]));
    bytes
}

/// 一张 `width` × `height` 的扩展格式（`VP8X`）WebP；`animated` 的带动画位。
///
/// # Panics
///
/// 长度放不进头里那一格的时候（样本都很小，不会）。
#[must_use]
pub fn webp(width: u32, height: u32, animated: bool) -> Vec<u8> {
    let mut bytes = b"RIFF\x00\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00".to_vec();
    bytes.push(if animated { 0x02 } else { 0 });
    bytes.extend_from_slice(&[0, 0, 0]);
    bytes.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    bytes.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    let size = u32::try_from(bytes.len() - 8).expect("小");
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    bytes
}

/// 一段 MP4 的开头（`ftyp` 盒子），后面补 `pad` 个字节。
#[must_use]
pub fn mp4(pad: usize) -> Vec<u8> {
    let mut bytes = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isomiso2".to_vec();
    bytes.resize(bytes.len() + pad, 0);
    bytes
}

/// 一段 Matroska 家族的开头（EBML 头，`DocType` 是 `doc_type`），后面补 `pad` 个字节：`webm` 的是 WebM。
///
/// # Panics
///
/// 长度放不进头里那一格的时候（样本都很小，不会）。
#[must_use]
pub fn ebml(doc_type: &str, pad: usize) -> Vec<u8> {
    let mut body = vec![0x42, 0x86, 0x81, 0x01, 0x42, 0x82];
    body.push(0x80 | u8::try_from(doc_type.len()).expect("短"));
    body.extend_from_slice(doc_type.as_bytes());
    let mut bytes = vec![
        0x1A,
        0x45,
        0xDF,
        0xA3,
        0x80 | u8::try_from(body.len()).expect("短"),
    ];
    bytes.extend(body);
    bytes.resize(bytes.len() + pad, 0);
    bytes
}
