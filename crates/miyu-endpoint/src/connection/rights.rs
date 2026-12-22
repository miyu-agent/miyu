//! 核心拉起的扩展能调什么（施工 X-30，`internal/blueprint/extensions.md`「谁能调」，`05-内核接口.md` 第三节、I5）：每个方法照这张表
//! 挡，三种：只给人的回 `local_only`；要某项能力的，包手里没有就回 `needs_approval`，`data.capabilities` 是缺的那一项；都能调的
//! 照常。包手里有的照开关文件里批过的算（施工 SU-2 中，出厂的包算全有），见 `extensions::held`。
//!
//! 表里没有的方法当只给人：新方法默认不对扩展开，加方法的人要在这里写明谁能调。门禁的「文档」一项查代码里分发的方法都在这张表里
//! （`xtask/src/rights.rs`）。头的连接不经这里。

use serde_json::{Value, json};

use miyu_config::package::Capability;

use crate::Core;
use crate::refusal::Refusal;
use crate::wire::Request;

/// 扩展调一个方法要什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Right {
    /// 只给人：改人的设置、权限、信任，替人回答，装卸软件。
    People,
    /// 要清单声明了这项能力。
    Needs(Capability),
    /// 都能调。
    Anyone,
}

/// 扩展调 `method`（参数 `params`）要什么。有几样照参数分：带 `as` 的是代表平台上的人，`venue.*` 的事件只给桥，`provide` 里有工具
/// 的才要 `tools`（空的照收：斜杠命令、搜索要先 `provide` 一次），订阅照流分。
pub(super) fn right(method: &str, params: &Value) -> Right {
    use Capability::{
        ActForExternal, ContextSystem, EventsRead, EventsWrite, FsRead, LoginPage, MemoryWrite,
        ModelDriver, Network, Notify, PackagesCall, SessionsDrive, Tools, Widgets,
    };
    use Right::{Anyone, Needs, People};
    let acting = params.get("as").is_some_and(|acting| !acting.is_null());
    match method {
        "session.send" | "command.run" if acting => Needs(ActForExternal),
        // 场所会话的沙盒开关（施工 SEC-10）：只给平台桥，同 `as`。
        "session.configure" if params.get("sandbox").is_some_and(|sandbox| !sandbox.is_null()) => {
            Needs(ActForExternal)
        }
        "events.append"
            if params
                .get("kind")
                .and_then(Value::as_str)
                .is_some_and(|kind| kind.starts_with("venue.")) =>
        {
            Needs(ActForExternal)
        }
        "provide"
            if params
                .get("tools")
                .and_then(Value::as_array)
                .is_some_and(|tools| !tools.is_empty()) =>
        {
            Needs(Tools)
        }
        // 替本机打开的页面换登录票（施工 LP-1）：只认 `via` 是 `page` 的，别的写法、不写的照旧只给人。
        "login.ticket" if params.get("via").and_then(Value::as_str) == Some("page") => {
            Needs(LoginPage)
        }
        "subscribe" => match params.get("stream").and_then(Value::as_str) {
            Some("events" | "view" | "sessions") => Needs(EventsRead),
            Some("projects" | "schedules" | "notices" | "package" | "prefs") => People,
            _ => Anyone,
        },
        // 不写 `to`、只带事实开一轮的（施工 O-64）同只记事实的 `session.note`（施工 R3S-3，项目主人 2026-11-02 定）：开一轮比
        // 只记下影响还大，权限不该更松。
        "session.respond"
            if params
                .get("to")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty) =>
        {
            Needs(ActForExternal)
        }
        // 驱动会话。
        "session.create" | "session.send" | "session.interrupt" | "session.withdraw"
        | "session.revert" | "session.unrevert" | "session.redo" | "session.compact"
        | "session.clear" | "session.configure" | "session.fork" | "session.set_meta"
        | "session.retitle" | "session.respond" | "command.run" | "job.stop" => Needs(SessionsDrive),
        // 删会话（施工 Y-2 上，项目主人 10-23 定场所会话的删放在平台的后台）：只删得掉碰得到的，照 `checks.rs` 查。
        "session.delete" => Needs(SessionsDrive),
        // 定时任务（施工 J-1 下，改的施工 J-5）。施工 J-4 起扩展也能建，只看得到、改得了自己建的（`schedules/methods.rs`）。
        "schedule.add" | "schedule.list" | "schedule.cancel" | "schedule.pause"
        | "schedule.resume" | "schedule.update" => Needs(SessionsDrive),
        // 包在会话里的状态（施工 TW-1）：只读写自己这个包的。
        "session.set_state" | "session.state" => Needs(SessionsDrive),
        // 读会话里的东西。
        "session.list"
        | "session.recap"
        | "session.tools"
        | "session.context"
        | "session.usage_parts"
        | "session.quota"
        | "session.prompts"
        | "view.page"
        | "view.detail"
        | "job.output"
        | "shell.output" => Needs(EventsRead),
        "events.append" => Needs(EventsWrite),
        // 扩展提供的模型驱动交的增量（施工 MD-2）：是通知，读循环照 `call` 交给核心发出去的那一次，不过这张表；没批 `model.driver`
        // 的收不到 `driver.call`，交来的对不上，丢掉。
        "driver.delta" => Needs(ModelDriver),
        // 扩展驱动进行中请核心问人（施工 ACP-8）：只认这个连接上在进行的那一次 `driver.call`。
        "driver.approve" => Needs(ModelDriver),
        // 代表平台上的人、场所的原语（`venue.delivered`、`venue.recalled` 是 `events.append` 里只给桥的两种事件）。
        "session.note" | "venue.binding" | "venue.delivered" | "venue.recalled"
        | "venue.records" | "venue.plugins" | "venue.session" | "venue.sessions" => {
            Needs(ActForExternal)
        }
        "memory.remember" | "memory.import" | "memory.update" | "memory.forget" | "memory.restore"
        | "memory.dream" | "memory.dream_stop" | "memory.card_update" | "memory.card_forget"
        | "kb.add" | "kb.create" | "kb.update" | "kb.mount" | "kb.remove" | "kb.delete"
        | "kb.reindex" => Needs(MemoryWrite),
        "fs.list" | "fs.find" | "fs.realpath" | "fs.read" => Needs(FsRead),
        "link.preview" => Needs(Network),
        "widget.set" | "widget.clear" => Needs(Widgets),
        "system.append" => Needs(ContextSystem),
        "package.call" | "bus.call" => Needs(PackagesCall),
        // 给人发通知（施工 VL-1）：装的时候批，核心再照包、照那一句限流。
        "notice.post" => Needs(Notify),
        // 导出会话的原始包（施工 SE-1 上）：和事件流一个级别、还带着 blob，只给人的头。
        "session.export" => People,
        // 导入原始包（施工 SE-1 下）：外面来的包导进来就是这个人的会话，只给人的头。
        "session.import" => People,
        // 把只读存档转成能接着聊的（施工 ARC-1）：存档是人导进来的，转不转由人定。
        "session.unarchive" => People,
        // 回收处（施工 TRI-2）：看、恢复、真删删了的会话，只给人的头。
        "trash.list" | "trash.restore" | "trash.purge" | "trash.clear" => People,
        // 头开着哪个会话（施工 HV-1）：只有人的头开会话。
        "session.viewing" => People,
        // 认领发后台通知（施工 TR-1）：托盘这样给人弹系统通知的头才认领。
        "notices.claim" => People,
        // 看本机任意一处的包文件夹、包文件（施工 IN-4）：同装，只给人。
        "package.info" if params.get("path").is_some_and(|path| !path.is_null()) => People,
        // 都能调：读配置和密钥的名字、附件、展示的文件（谁读得到照会话判，施工 SW-1）、模型、给人看的字、装了什么、带来的内容、人格和预设、技能、脚本、记忆和知识库读的。
        "hello" | "unsubscribe" | "provide" | "human.get" | "blob.put" | "blob.get" | "session.shown"
        | "blob.open" | "blob.write" | "blob.close" | "bus.list" | "command.catalog" | "config.check"
        | "config.get" | "config.schema" | "config.set" | "secret.list" | "content.list"
        | "content.read" | "kb.documents" | "kb.list" | "kb.read" | "kb.search"
        | "login.redeem" | "memory.cards" | "memory.list" | "memory.search" | "memory.turns"
        | "mermaid.render" | "model.call" | "model.embed" | "model.list" | "package.check"
        | "package.emit" | "package.files" | "package.info" | "package.list" | "package.logo" | "package.methods"
        | "package.owns" | "persona.avatar" | "persona.background" | "persona.background_dark" | "persona.get"
        | "feature.offer" | "persona.list" | "persona.read" | "port.claim" | "port.release" | "preset.get"
        | "preset.list" | "provider.catalog"
        | "provider.detect" | "provider.test" | "driver.check" | "script.list" | "skill.list" | "status.words" | "usage.query"
        | "usage.convert" => {
            Anyone
        }
        // 只给人：替人回答、改权限和工作目录、终端会话、访问密码和登录、叫核心停下（施工 DT-4 下）、改人格预设、装卸软件包、改配置和密钥、项目。
        "session.answer"
        | "session.set_permission_level"
        | "session.set_workspace"
        | "session.terminal"
        | "session.set_terminal"
        | "account.logout"
        | "account.avatar"
        | "account.set_avatar"
        | "account.setup"
        | "account.setup_code"
        | "core.stop"
        | "port.list"
        | "login.ticket"
        | "preset.set"
        | "preset.delete"
        | "persona.set"
        | "persona.delete"
        | "package.install"
        | "package.remove"
        | "package.reset"
        | "package.enable"
        | "package.disable"
        | "package.restart"
        | "package.sync"
        | "package.search"
        | "package.clean"
        | "package.upgrades"
        | "package.upgrade"
        | "package.file"
        | "package.page"
        | "mcp.list"
        | "mcp.restart"
        | "mcp.login"
        | "mcp.login_finish"
        | "mcp.logout"
        | "mcp.set"
        | "mcp.remove"
        | "skill.remove"
        | "feature.set"
        | "config.trust"
        | "secret.set"
        | "provider.rename"
        | "secret.delete"
        | "extension.enable"
        | "extension.disable"
        | "extension.restart"
        | "extension.stop"
        | "extension.start"
        | "extension.status"
        | "project.list"
        | "project.create"
        | "project.update"
        | "project.delete"
        // 头自己的设置（施工 HP-1）：只给头，扩展、平台桥都不行。
        | "prefs.get"
        | "prefs.set"
        // 整个核心的检查（施工 Y-2 下下上补进表：原来照「表里没有的当只给人」落到这里）。
        | "check" => People,
        // 核心发出去的（反向调用、推送），扩展调了没有意义；写明了门禁才认得全。
        "tool.call" | "tool.cancel" | "command.call" | "method.call" | "search.query" | "schedule.fired"
        | "user.append" | "tool.guard" | "guard.cancel" | "tool.after" | "widget.watch" | "widget.unwatch" | "view.add" | "view.append"
        | "view.update" | "view.remove" | "view.hidden" | "package.progress"
        // 扩展提供的模型驱动（施工 MD-2）：核心发的调用、不等了；扩展交的增量是通知，不进这张表。
        | "driver.call" | "driver.encode" | "driver.models" | "driver.cancel" => People,
        _ => People,
    }
}

/// 包 `package` 的连接手里有的能力：照开关文件里批过的算（施工 SU-2 中）；读不成的、不是扩展的没有。
pub(super) fn declared(core: &Core, package: &str) -> Vec<Capability> {
    crate::extensions::held(core, package)
}

/// 扩展的这一条请求被挡的话，挡的那一句；放行的没有。
pub(super) fn refuse(request: &Request, declared: &[Capability]) -> Option<Refusal> {
    match right(&request.method, &request.params) {
        Right::People => Some(Refusal::LOCAL_ONLY),
        Right::Needs(capability) if !declared.contains(&capability) => {
            Some(Refusal::needs_approval(json!([capability.as_str()])))
        }
        Right::Needs(_) | Right::Anyone => None,
    }
}
