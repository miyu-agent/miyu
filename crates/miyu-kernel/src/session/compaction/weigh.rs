//! 估一条事件多大用的几样：图片、文件的价钱（施工 6-3 上），照这个会话的组装器写成的块估（施工 CT-2，[`Weigh`]），本地估算
//! 和真值的倍数（施工 CT-2，[`Scale`]），换策略快照时前缀变了多少（施工 PH-2，[`Shift`]）。

use crate::estimate::{self, Flat, Price, Scale, Weigh, WithImages};
use crate::event::Shift;
use crate::history::History;
use crate::request::Request;
use crate::session::{Policy, Session};

impl Session {
    /// 估算图片、文件的办法：驱动交了图片算法的照它，别的照策略里的固定数。策略里没有压缩、没交限额的，没有。
    pub(in crate::session) fn price(&self) -> Option<WithImages<'_>> {
        Some(WithImages {
            images: self.limits.as_ref()?.images.as_deref(),
            flat: self.policy.compaction.as_ref()?.price,
        })
    }

    /// 这个会话现在的模型上，本地估算和真值的倍数（[`estimate::scale`]）；没交限额的是一倍。
    pub(in crate::session) fn scale(&self) -> Scale {
        self.limits.as_ref().map_or(Scale::ONE, |limits| {
            estimate::scale(&self.history, &limits.model)
        })
    }

    /// 换成策略 `new` 时请求前缀变了多少（施工 PH-2，`compaction.md` 第一条第 1 款）：照现在的和 `new` 的组装器、同一段有效历史
    /// 各组装一份，前缀（工具面、system、示范对话，[`estimate::prefix`]）的估算差和示范对话的条数差，新的减旧的。没交限额、
    /// 策略里没有压缩的，图片、文件照 0 算：两份里同样的图一样多，差里本来就抵掉了。
    pub(in crate::session) fn shift_to(&self, new: &Policy) -> Shift {
        let free = Flat { image: 0, file: 0 };
        let priced = self.price();
        let price: &dyn Price = match &priced {
            Some(price) => price,
            None => &free,
        };
        let old = self.policy.assembler.assemble(&self.history);
        let new = new.assembler.assemble(&self.history);
        let tokens = |request: &Request| signed(estimate::prefix(request, price));
        let demos = |request: &Request| signed(request.stable.min(request.messages.len()));
        Shift {
            tokens: tokens(&new).saturating_sub(tokens(&old)),
            messages: demos(&new).saturating_sub(demos(&old)),
        }
    }

    /// 照有效历史 `history` 估一条事件进请求以后多大（[`Weigh`]）：照这个会话的组装器写成的块数，图片、文件照 `price`。
    pub(in crate::session) fn weigh<'a>(
        &'a self,
        history: &'a History,
        price: &'a dyn Price,
    ) -> Weigh<'a> {
        Weigh {
            assembler: self.policy.assembler.as_ref(),
            history,
            price,
        }
    }
}

/// 一个数换成有符号的，大到放不下的停在顶上（不会出现：估算、条数都远小于它）。
fn signed(number: impl TryInto<i64>) -> i64 {
    number.try_into().unwrap_or(i64::MAX)
}
