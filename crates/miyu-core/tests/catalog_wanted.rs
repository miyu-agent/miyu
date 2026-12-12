//! 目录只在用得到的时候取（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：没人要的不取，`update` 关着的
//! 不取；要新的旧过 `every` 才取；查不到的同一批只补取一次，取过的记在 `meta`；失败了照各自的时长再试。

use std::time::{Duration, SystemTime};

use tokio::sync::{mpsc, watch};

use miyu_core::models::catalog::Meta;
use miyu_core::models::refresh::{AGAIN_NOW, RETRY, RETRY_MISSING, Schedule, due};
use miyu_http::testkit::Server;
use miyu_session::CatalogWant;

use crate::catalog::{Dir, catalog, data, ok, refresher};

#[test]
fn due_follows_what_was_wanted() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let day = Duration::from_secs(86_400);
    let fresh = CatalogWant::Fresh;
    let lacking = CatalogWant::Missing(vec!["p/new".to_string()]);
    let tried = ["p/new".to_string()];
    let hour_ago = Some((now - Duration::from_secs(3600), &tried[..]));
    let old = Some((now - 2 * day, &[][..]));
    assert!(due(now, &fresh, None, day, None), "没有一份：取");
    assert!(
        !due(now, &fresh, hour_ago, day, None),
        "一小时前取的，不到一天：不取"
    );
    assert!(due(now, &fresh, old, day, None), "旧过一天：取");
    assert!(
        !due(now, &fresh, old, day, Some(now - Duration::from_secs(60))),
        "一分钟前失败过：一小时内不再试"
    );
    assert!(due(now, &fresh, old, day, Some(now - RETRY)));
    assert!(!due(now, &lacking, hour_ago, day, None), "这一批取过：不取");
    assert!(
        due(now, &lacking, old, day, None),
        "这一批没取过：取，不看旧不旧"
    );
    assert!(
        due(
            now,
            &CatalogWant::Missing(vec!["p/other".to_string()]),
            hour_ago,
            day,
            None
        ),
        "换了一批：取"
    );
    assert!(
        !due(now, &lacking, old, day, Some(now - Duration::from_secs(60))),
        "补取失败了：五分钟内不再试"
    );
    assert!(due(now, &lacking, old, day, Some(now - RETRY_MISSING)));
    // 手里一份都没有（施工 LW-39：全新安装、一直离线）：要新的也照五分钟再试。
    assert!(
        due(now, &fresh, None, day, Some(now - RETRY_MISSING)),
        "没有一份：五分钟后再试"
    );
    assert!(!due(
        now,
        &fresh,
        None,
        day,
        Some(now - Duration::from_secs(60))
    ));
    // 补取的那一批都在取过的里面（有目录以后查不到的变少了）：不取。
    let fewer = CatalogWant::Missing(Vec::new());
    let wider = ["p/new".to_string(), "p/local".to_string()];
    assert!(!due(now, &fewer, Some((now, &wider[..])), day, None));
    assert!(
        !due(now, &lacking, Some((now, &wider[..])), day, None),
        "是取过的那一批的一部分"
    );
}

#[tokio::test]
async fn the_catalog_is_fetched_only_when_wanted() {
    let dir = Dir::new();
    let data = data();
    let server = Server::start(vec![
        ok(&catalog("first"), "\"v1\""),
        ok(&catalog("second"), "\"v2\""),
    ])
    .await;
    let settings = |update: bool| Schedule {
        update,
        url: Some(format!("{}/api.json", server.base_url)),
        every: Duration::from_secs(86_400),
    };
    let refresher = refresher(&dir, &data);
    let cache = refresher.cache.clone();
    let (sender, receiver) = watch::channel(settings(true));
    let (wanted, wants) = mpsc::unbounded_channel();
    let running = tokio::spawn(refresher.run(receiver, wants));
    let settle = || tokio::time::sleep(Duration::from_millis(300));
    // 起来了、缓存里什么都没有，没人要：不取。
    settle().await;
    assert!(server.received().is_empty(), "没人要不取");
    // `update` 关着：要了也不取。
    sender.send_replace(settings(false));
    wanted.send(CatalogWant::Fresh).expect("收得到");
    settle().await;
    assert!(server.received().is_empty(), "关掉 update 不取");
    // 打开了、要新的：缓存里没有，取。
    sender.send_replace(settings(true));
    wanted.send(CatalogWant::Fresh).expect("收得到");
    let waited = tokio::time::timeout(Duration::from_secs(10), async {
        while data.catalog().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "要了就取");
    // 刚取过：再要新的不取。
    wanted.send(CatalogWant::Fresh).expect("收得到");
    settle().await;
    assert_eq!(server.received().len(), 1, "刚取过不再取");
    // 配置里写的查不到：这一批没为它取过，补取一次，记进 `meta`。
    let lacking = vec!["p/new".to_string()];
    wanted
        .send(CatalogWant::Missing(lacking.clone()))
        .expect("收得到");
    settle().await;
    assert_eq!(server.received().len(), 2, "补取一次");
    assert_eq!(
        Meta::read(&cache).map(|meta| meta.missing),
        Some(lacking.clone())
    );
    // 同一批再说：不再取（核心每次起来、配置每次改都会说一遍）。
    wanted.send(CatalogWant::Missing(lacking)).expect("收得到");
    settle().await;
    assert_eq!(server.received().len(), 2, "同一批只补一次");
    drop(sender);
    tokio::time::timeout(Duration::from_secs(60), running)
        .await
        .expect("配置没了就停")
        .expect("没有 panic");
}

/// 中转上目录里永远没有的模型（施工 LW-39 补：认不出的中转、照名字也对不上的也算查不到）：同一批取过一次，记进缓存的
/// `meta`；核心重启以后（新的后台更新、新的 `ModelData`，同一个缓存目录）再说同一批不再取，换了一批才取。
#[tokio::test]
async fn the_same_lacking_batch_is_not_fetched_again_after_a_restart() {
    let dir = Dir::new();
    let server = Server::start(vec![
        ok(&catalog("first"), "\"v1\""),
        ok(&catalog("second"), "\"v2\""),
    ])
    .await;
    let schedule = Schedule {
        update: true,
        url: Some(format!("{}/api.json", server.base_url)),
        every: Duration::from_secs(86_400),
    };
    let lacking = vec!["relay/my-own-alias".to_string()];
    let settle = || tokio::time::sleep(Duration::from_millis(300));
    // 跑一个核心：说 `wants` 里的每一样，等它处理完，停下。
    let run_once = |wants: Vec<CatalogWant>| {
        let refresher = refresher(&dir, &data());
        let schedule = schedule.clone();
        async move {
            let (sender, receiver) = watch::channel(schedule);
            let (wanted, receiving) = mpsc::unbounded_channel();
            let running = tokio::spawn(refresher.run(receiver, receiving));
            for want in wants {
                wanted.send(want).expect("收得到");
                settle().await;
            }
            drop(sender);
            tokio::time::timeout(Duration::from_secs(60), running)
                .await
                .expect("配置没了就停")
                .expect("没有 panic");
        }
    };
    run_once(vec![CatalogWant::Missing(lacking.clone())]).await;
    assert_eq!(server.received().len(), 1, "第一次查不到：补取一次");
    // 重启两次：起来时照旧把同一批说一遍。
    run_once(vec![CatalogWant::Missing(lacking.clone())]).await;
    run_once(vec![CatalogWant::Missing(lacking.clone())]).await;
    assert_eq!(server.received().len(), 1, "重启以后同一批不再取");
    // 换了一批（新配了一个查不到的模型）：取一次。
    let mut wider = lacking;
    wider.push("relay/gpt-6.3-astra".to_string());
    run_once(vec![CatalogWant::Missing(wider)]).await;
    assert_eq!(server.received().len(), 2, "新的一批取一次");
}

/// 刷新模型列表时要目录（施工 LW-39 补）：不看 `every`，上次取到不到一分钟的不取（防连点），失败了五分钟内不再试。
#[test]
fn due_now_ignores_every_but_not_a_fetch_a_minute_ago() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let day = Duration::from_secs(86_400);
    let at = |ago: Duration| Some((now - ago, &[][..]));
    let asked = CatalogWant::Now;
    assert!(due(now, &asked, None, day, None), "没有一份：取");
    assert!(
        due(now, &asked, at(Duration::from_secs(3600)), day, None),
        "一小时前取的，没旧过一天：也取"
    );
    assert!(due(now, &asked, at(AGAIN_NOW), day, None));
    assert!(
        !due(now, &asked, at(Duration::from_secs(30)), day, None),
        "半分钟前取到过：不取"
    );
    let old = at(Duration::from_secs(3600));
    assert!(
        !due(now, &asked, old, day, Some(now - Duration::from_secs(60))),
        "一分钟前失败过：五分钟内不再试"
    );
    assert!(due(now, &asked, old, day, Some(now - RETRY_MISSING)));
}

/// 刷新模型列表时目录也取一次：没旧也取，一分钟内再点不取，`update` 关着不取。
#[tokio::test]
async fn refreshing_the_list_fetches_the_catalog_even_when_fresh() {
    let dir = Dir::new();
    let data = data();
    let server = Server::start(vec![
        ok(&catalog("first"), "\"v1\""),
        ok(&catalog("second"), "\"v2\""),
    ])
    .await;
    let settings = |update: bool| Schedule {
        update,
        url: Some(format!("{}/api.json", server.base_url)),
        every: Duration::from_secs(86_400),
    };
    // 缓存里有一份一小时前取的：没旧过一天。
    crate::catalog::put_compact(
        &dir.at("cache"),
        &catalog("cached"),
        Some(
            &miyu_kernel::time::Timestamp::from_unix_millis(
                i64::try_from(
                    (SystemTime::now() - Duration::from_secs(3600))
                        .duration_since(SystemTime::UNIX_EPOCH)
                        .expect("在纪元以后")
                        .as_millis(),
                )
                .expect("放得下"),
            )
            .expect("在范围里")
            .to_string(),
        ),
    );
    let refresher = refresher(&dir, &data);
    let (sender, receiver) = watch::channel(settings(false));
    let (wanted, wants) = mpsc::unbounded_channel();
    let running = tokio::spawn(refresher.run(receiver, wants));
    let settle = || tokio::time::sleep(Duration::from_millis(300));
    wanted.send(CatalogWant::Now).expect("收得到");
    settle().await;
    assert!(server.received().is_empty(), "关掉 update 不取");
    sender.send_replace(settings(true));
    wanted.send(CatalogWant::Fresh).expect("收得到");
    settle().await;
    assert!(server.received().is_empty(), "没旧过一天：要新的不取");
    wanted.send(CatalogWant::Now).expect("收得到");
    settle().await;
    assert_eq!(server.received().len(), 1, "刷新：没旧也取");
    wanted.send(CatalogWant::Now).expect("收得到");
    settle().await;
    assert_eq!(server.received().len(), 1, "一分钟内再点不取");
    drop(sender);
    tokio::time::timeout(Duration::from_secs(60), running)
        .await
        .expect("配置没了就停")
        .expect("没有 panic");
}
