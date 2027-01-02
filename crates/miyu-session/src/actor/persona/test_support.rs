//! 换快照的测试共用的（施工 P-2 下从 `tests.rs` 挪出来）：一个临时数据根，Miyu 住在里面；有预设的会话
//! （施工 O-2 中从 `preset_tests.rs` 挪出来，目录换代的测试也用）。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use miyu_config::Values;
use miyu_kernel::id::VenueId;
use miyu_kernel::tool::Access;
use miyu_policy::features::{Feature, Features};
use miyu_policy::memory::MemoryScope;
use miyu_policy::preset::{self, Chosen};
use miyu_store::env::{Env, Platform};
use miyu_store::presets::Presets;
use miyu_store::root::DataRoot;
use miyu_tool::Tool;
use miyu_tool::testkit::{Act, Fake};

use super::*;
use crate::agents::Offers;
use miyu_tool::Catalog;

/// 临时目录：用完删掉。
pub(super) struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// 一个临时数据根，Miyu 的人设是 `persona`。
pub(super) fn scratch_root(name: &str, persona: &str) -> (Scratch, DataRoot) {
    let scratch =
        Scratch(std::env::temp_dir().join(format!("miyu-persona-{name}-{}", std::process::id())));
    let env = Env {
        platform: Platform::current(),
        miyu_home: Some(scratch.0.join("data").into_os_string()),
        home: None,
        xdg_cache_home: None,
        local_app_data: None,
        miyu_resources: None,
        exe: None,
    };
    let root = DataRoot::locate(&env).expect("MIYU_HOME 是绝对路径");
    root.prepare().expect("临时目录里建得了骨架");
    write(&root, "persona.md", persona);
    (scratch, root)
}

/// 写 Miyu 的一份字。
pub(super) fn write(root: &DataRoot, file: &str, text: &str) {
    let dir = root.path().join("root/personas/miyu/prompts");
    std::fs::create_dir_all(&dir).expect("建得了人格目录");
    std::fs::write(dir.join(file), text).expect("写得进");
}

/// 基础系统两件、记忆一件。
pub(super) fn catalog() -> Catalog {
    let fake = |name: &str| -> Arc<dyn Tool> { Fake::new(name, Access::Read, Act::Echo) };
    Catalog::in_packages([
        ("basesystem", vec![fake("read"), fake("shell")]),
        ("memory", vec![fake("remember")]),
    ])
    .expect("合写法")
}

/// 装了的功能（施工 F-3 上）：基础系统、人格记忆、人设遵循提醒各算一个，编号和包一样；出厂默认装着的 `env` 包的几个环境功能
/// （施工 ENV-1）。
pub(super) fn installed() -> Features {
    let feature = |id: &str, package: &str| Feature {
        id: id.to_string(),
        package: package.to_string(),
        tools: Vec::new(),
        service: None,
        script: None,
    };
    Features::new(
        ["basesystem", "memory", "roleplay"]
            .into_iter()
            .map(|id| feature(id, id))
            .chain(
                miyu_policy::shown::ALL
                    .into_iter()
                    .map(|id| feature(id, miyu_policy::shown::PACKAGE)),
            )
            .collect(),
    )
}

/// 一个会话：人格 Miyu，预设是数据根里的 `p.toml`（内容 `text`），照它筛好的工具面、算好的范围拼的快照。
pub(super) fn setup(name: &str, text: &str) -> (Scratch, DataRoot, Refresh) {
    setup_in(name, text, catalog())
}

/// 同 [`setup`]，工具目录是 `tools`。
pub(super) fn setup_in(name: &str, text: &str, tools: Catalog) -> (Scratch, DataRoot, Refresh) {
    let (scratch, root) = scratch_root(name, "You are Miyu.\n");
    write_preset(&root, text);
    let resources = ResourceRoot::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources"));
    let personas = Personas::new(&resources, &root);
    let presets = Presets::new(&resources, &root);
    let found = presets.find("p").expect("找得到预设");
    let chosen = Chosen::new(found.id, found.file, &installed());
    let venue = VenueId::parse("local").expect("场所合写法");
    let scope = if chosen.file.opens(preset::MEMORY) {
        MemoryScope::Persona
    } else {
        MemoryScope::Off
    };
    let face = Agents::face(
        &tools,
        crate::agents::Site {
            venue: &venue,
            group: false,
            unsandboxed: false,
        },
        None,
        &Offers::of(&Values::default(), Vec::new()),
        true,
        crate::agents::Holds {
            memory: scope,
            knowledge: crate::agents::Reach::Save,
        },
        Some((&chosen.file, Some(&installed()))),
    );
    let parts = Parts {
        name: Some("miyu".to_string()),
        texts: personas.find("miyu").expect("找得到 Miyu").texts,
        attended: true,
        face,
        memory: Some(scope.as_str().to_string()),
        child: false,
        preset: Some(chosen.pin()),
        roleplay: true,
        group: None,
        foreground: false,
        show_hint: true,

        knowledge: None,
        skills: Default::default(),
        profile: None,
        project: None,
        appended: Default::default(),
        bare: false,
        plugin_tools: Vec::new(),
        local: true,
        steps: miyu_policy::steps::StepLimits::of(miyu_policy::steps::Watched::Attended, None),
        search: None,
        layout: miyu_policy::LAYOUT,
    };
    let snapshot = build(&resources, parts).expect("拼得成");
    let refresh = Refresh {
        personas,
        resources,
        blobs: Blobs::new(root.blobs()),
        snapshot: Box::new(snapshot),
        child: false,
        presets: Some(PresetPlaces {
            presets,
            features: installed(),
            offers: None,
            overrides: None,
            edits: None,
            off: None,
        }),
        seen: Some(Shelf::new(tools.clone()).edition()),
        tools: Shelf::new(tools),
        prefix: std::sync::Arc::default(),
        venue,
        lineage: None,
        unsandboxed: false,
        knowledge: None,
        skills: None,
        images: true,
        projects: std::path::PathBuf::from("no-such-projects.json"),
        room: Default::default(),
        plugins: Default::default(),
        frozen: false,
        unsaved: false,
        baseline: None,
    };
    (scratch, root, refresh)
}

pub(super) fn write_preset(root: &DataRoot, text: &str) {
    let dir = root.path().join("root/presets");
    std::fs::create_dir_all(&dir).expect("建得了预设目录");
    std::fs::write(dir.join("p.toml"), text).expect("写得进");
}

pub(super) fn look_now(refresh: &Refresh) -> Seen {
    look(
        refresh,
        &Values::default(),
        &refresh.tools.edition(),
        Default::default(),
        None,
    )
}

pub(super) fn names(snapshot: &Snapshot) -> Vec<&str> {
    snapshot
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect()
}

/// 快照里拼好、交给她的字（施工 SF-1）：system，和挪成事实的几段（核心的几行、调工具的程序、show、供应商侧工具、技能、知识库）
/// 的原文，块和块之间空一行。旧摆法的那几格是空的，就是 system。
pub(super) fn prompted(snapshot: &miyu_policy::Snapshot) -> String {
    let facts = &snapshot.core.facts;
    let pieces = [
        &facts.host,
        &facts.clicall,
        &facts.show,
        &facts.hosted,
        &snapshot.skills,
        &snapshot.knowledge,
        &facts.permission_rule,
    ];
    let mut all = vec![snapshot.system.trim_end().to_string()];
    if snapshot.layout > 0 {
        all.extend(
            pieces
                .into_iter()
                .flatten()
                .map(|piece| piece.trim_end().to_string()),
        );
    }
    all.retain(|piece| !piece.is_empty());
    all.join("\n\n")
}
