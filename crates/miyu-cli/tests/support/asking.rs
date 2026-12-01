//! 完全放开下还要确认的那一步（施工 SEC-8）：高危命令起直接拒、不问以后，要确认的只剩装包这一类，几个测试拿它引出确认。

/// 出厂的工具，`base-packages` 那一包换成一件上工具面的假 `package`（访问类别 `install`，施工 SEC-8）：完全放开下装包每次都问
/// 人，没人能确认的 `miyu ask` 引出「有一步要确认没做」。出厂的 `package` 不上工具面（只给会话里的 `miyu pkg` 经通道调），她直接
/// 调不到；完全放开下要确认的只剩它这一类（高危命令施工 SEC-8 起直接拒、不问）。
pub fn asking_tools() -> miyu_tool::Catalog {
    use miyu_tool::testkit::{Act, Fake};
    let fake = Fake::new(
        miyu_tool::PACKAGE,
        miyu_kernel::tool::Access::Install,
        Act::Echo,
    );
    super::shipped_tools()
        .replacing("base-packages", vec![fake])
        .expect("合写法")
}

/// 她调一次 `package` 装 `kit`：完全放开下也要确认（施工 SEC-8，[`asking_tools`]）。
pub fn install() -> miyu_session::testkit::Play {
    miyu_session::testkit::Play::calls(&[(miyu_tool::PACKAGE, r#"{"install":"kit"}"#)])
}
