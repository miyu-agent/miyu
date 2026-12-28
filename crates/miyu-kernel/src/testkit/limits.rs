//! 替身和压缩有关的几样（施工 6-2、6-3 上）：交模型限额，回摘要请求；手动压缩（施工 6-8）；清空（施工 6-8 补）。

use super::Stage;
use super::script::Line;
use crate::id::CommandId;
use crate::session::{Command, Input, Limits};

impl Stage {
    /// 交模型限额：替身的模型，窗口和最大输出照给的，图片照策略里的固定数（施工 6-2 上）。
    pub fn limits(&mut self, window: Option<u64>, max_output: Option<u64>) {
        self.limits_with(Limits {
            model: super::respond::model(),
            window,
            max_output,
            images: None,
            blind: false,
            identity: None,
        });
    }

    /// 交模型限额，照给的原样：带图片算法的用它（施工 6-3 上）。
    pub fn limits_with(&mut self, limits: Limits) {
        self.limits = Some(limits.clone());
        self.run(Input::Limits(limits));
    }

    /// 换过去的模型的限额（施工 CT-6）：从现在起回答的也是它，和真的一样，`model.called` 上写它的名字。
    ///
    /// # Panics
    ///
    /// `model` 不合模型名的写法。
    pub fn limits_of(&mut self, model: &str, window: u64) {
        let mut limits = Limits {
            model: super::respond::model(),
            window: Some(window),
            max_output: None,
            images: None,
            blind: false,
            identity: None,
        };
        limits.model.model = crate::id::ModelName::parse(model).unwrap_or_else(|e| panic!("{e}"));
        self.limits_with(limits);
    }

    /// 这时回答的是哪个模型：交过限额的照它，没交过的是替身自己的。
    pub(super) fn answering(&self) -> crate::origin::Model {
        self.limits
            .as_ref()
            .map_or_else(super::respond::model, |limits| limits.model.clone())
    }

    /// 改「磁盘」上的日志再载入（施工 CT-6）：装成以前的版本写的。
    pub fn rewrite(&mut self, change: impl FnMut(&mut crate::event::Event)) {
        self.log.iter_mut().for_each(change);
        self.crash();
    }

    /// 从现在起，最后一块是 `instruction` 的请求是摘要请求，一律照 `line` 回，不占剧本：随机的剧本事先不知道哪一次
    /// 会压（施工 6-2 上）。
    pub fn summarize_with(&mut self, instruction: &str, line: Line) {
        self.summaries = Some((instruction.to_string(), line));
    }

    /// 手动压缩，附上 `instructions`（施工 6-8，`session.compact`）。
    pub fn request_compaction(&mut self, instructions: Option<&str>) -> CommandId {
        self.command(Command::Compact {
            instructions: instructions.map(str::to_string),
        })
    }

    /// 这时的限额（`Session::context_limits`，施工 AC-1 起测报不报压缩线）。
    pub fn context_limits(&self) -> crate::session::ContextLimits {
        self.session.context_limits()
    }

    /// 到替身的此刻为止她干活的毫秒数，等人不算（施工 E-M 下，`Session::busy_ms`）。
    pub fn busy_ms(&self) -> u64 {
        self.session.busy_ms(self.now)
    }

    /// 清空上下文（施工 6-8 补，`session.clear`）。
    pub fn request_clear(&mut self) -> CommandId {
        self.command(Command::Clear)
    }
}
