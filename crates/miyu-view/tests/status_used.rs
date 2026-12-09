//! 底栏的上下文用量（`Status::used`）照哪一次调用算（施工 CT-3 统一底栏口径，#85）：驱动另报了上下文大小的照它，失败的调用
//! 不覆盖已经测得的。从 `status.rs` 挪出来（那一份到了 500 行）。

use std::sync::Arc;

use miyu_kernel::event::Usage;
use miyu_kernel::testkit::Line;
use miyu_view::Projector;

use crate::support::*;

#[test]
fn failed_model_calls_do_not_clobber_context_used_and_context_field_wins() {
    use miyu_kernel::event::{Body, CallResult};
    let mut stage = stage();
    stage.model([Line {
        usage: Some(Usage {
            uncached: 100,
            cache_read: 200,
            cache_write: 30,
            output: 5,
            reasoning: None,
            context: Some(500),
        }),
        ..Line::says("Hi.")
    }]);
    stage.say("hello");
    let mut projector = Projector::new(Arc::new(texts("en")), None);
    let mut last_called = None;
    for event in stage.log() {
        if matches!(event.body, Body::ModelCalled(_)) {
            last_called = Some(event.clone());
        }
        drop(projector.event(event));
    }
    assert_eq!(
        projector.status().used,
        Some(500),
        "有 usage.context 时优先用它"
    );
    let mut failed = last_called.expect("有模型调用事件");
    if let Body::ModelCalled(called) = &mut failed.body {
        called.result = CallResult::Other("network".to_string());
        called.usage = Some(Usage {
            uncached: 10,
            cache_read: 0,
            cache_write: 0,
            output: 1,
            reasoning: None,
            context: None,
        });
    }
    drop(projector.event(&failed));
    assert_eq!(
        projector.status().used,
        Some(500),
        "失败调用不覆盖已测得的上下文用量"
    );
}
