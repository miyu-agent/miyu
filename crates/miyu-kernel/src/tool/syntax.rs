//! 补参数原文的语法（施工 JF-1）：模型写坏了的 JSON，只补两样看得准的，补完照常读。
//!
//! 2026-12-05 量主人本机的会话：`edit` 失败的 8 次里 2 次是参数读不成 JSON，都是一次改一大段 HTML、JS，
//! 一次把换行原样写进了字符串，一次有一处引号漏了转义。只补这两样：
//!
//! - 字符串里原样的控制字符（换行、回车、制表符和别的 `U+0000`～`U+001F`），换成转义的写法。
//! - 字符串里的引号，后面（跳过空白）跟着的不是 `,` `:` `}` `]`、也不是到头了的，当成字面的引号。跟着这几样的，
//!   可能真是字符串到头了，不猜，照字符串到头读。
//!
//! 补完还读不成的，照旧是读不成：别的写坏了的（缺逗号、多逗号、半截的、错的转义）不补。

/// 照上面两条补 `args`。补了的交回补好的原文；一处都没补的没有（原文本来读得成、或者坏在别处）。
pub(super) fn mend(args: &str) -> Option<String> {
    let mut out = String::with_capacity(args.len() + 16);
    let mut inside = false;
    let mut escaped = false;
    let mut mended = false;
    for (at, ch) in args.char_indices() {
        if !inside {
            inside = ch == '"';
            out.push(ch);
            continue;
        }
        if escaped {
            escaped = false;
            out.push(ch);
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                out.push(ch);
            }
            '"' if may_end(&args[at + 1..]) => {
                inside = false;
                out.push(ch);
            }
            '"' => {
                mended = true;
                out.push_str("\\\"");
            }
            '\n' => {
                mended = true;
                out.push_str("\\n");
            }
            '\r' => {
                mended = true;
                out.push_str("\\r");
            }
            '\t' => {
                mended = true;
                out.push_str("\\t");
            }
            control if u32::from(control) < 0x20 => {
                mended = true;
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            _ => out.push(ch),
        }
    }
    mended.then_some(out)
}

/// 字符串里的一个引号后面是 `rest`：跳过空白以后到头了、或者是 `,` `:` `}` `]` 的，这个引号可能是字符串的结尾。
fn may_end(rest: &str) -> bool {
    matches!(
        rest.trim_start_matches([' ', '\t', '\n', '\r'])
            .chars()
            .next(),
        None | Some(',' | ':' | '}' | ']')
    )
}
