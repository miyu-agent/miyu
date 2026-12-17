//! 常驻的事实多了一种（施工 KF-1，`internal/blueprint/venues.md`「记几块事实」第 4 条）：内核拒 `TooManyStanding`，协议说成参数
//! 不对，照记忆那几个方法的写法带上是第几块。

use super::Refusal;

impl Refusal {
    /// 参数不对，`data.field` 是 `keep`，`data.index` 是会多出第 17 种的那一块是第几块（从 0 数）。
    pub(crate) fn too_many_standing(index: usize) -> Refusal {
        let mut refusal = Refusal::bad_field("keep");
        if let Some(data) = refusal.data.as_mut() {
            data.insert("index".to_string(), serde_json::json!(index));
        }
        refusal
    }
}
