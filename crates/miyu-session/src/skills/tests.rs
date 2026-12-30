//! 技能那一块（施工 X-10 上）：一个技能一行，三格照模板转义；工具面上没有读文件的（施工 XG-2 上起照职能认，老快照照名字
//! `read`）、没有技能的没有这一块。

use std::path::Path;

use miyu_kernel::tool::Access;
use miyu_policy::skill::SkillHead;

use super::*;

fn listing(
    resources: &ResourceRoot,
    face: &[ToolEntry],
    skills: &[Skill],
) -> Result<Option<String>, SourceError> {
    Ok(catalog(resources, face, skills, false)?.block)
}

fn resources() -> ResourceRoot {
    ResourceRoot::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources"))
}

fn tool(name: &str) -> ToolEntry {
    ToolEntry {
        name: name.to_string(),
        description: String::new(),
        parameters: serde_json::from_str("{}").expect("是 JSON"),
        access: Access::Read,
        clicall: false,
        runs_commands: false,
        command_only: false,
        role: None,
        lazy_group: None,
        package: None,
    }
}

fn skill(name: &str, description: &str) -> Skill {
    let dir = Path::new("/data/home/admin/skills").join(name);
    Skill {
        head: SkillHead {
            name: name.to_string(),
            description: description.to_string(),
            display_name: std::collections::BTreeMap::new(),
            summary: std::collections::BTreeMap::new(),
            model_invocable: true,
            user_invocable: true,
            warnings: Vec::new(),
        },
        file: dir.join("SKILL.md"),
        dir,
        package: None,
        external: None,
        link: None,
    }
}

#[test]
fn each_skill_is_one_line_with_its_file() {
    let skills = [
        skill("notes", "Take notes. Use when asked to \"remember\"."),
        skill("pdf", "Read <b>PDF</b> files."),
    ];
    let block =
        listing(&resources(), &[tool("shell"), tool(LEGACY_READ)], &skills).expect("读得出");
    let file = |name: &str| {
        path_text(
            &Path::new("/data/home/admin/skills")
                .join(name)
                .join("SKILL.md"),
        )
    };
    assert_eq!(
        block,
        Some(format!(
            "Skills you can use, each with its instructions in the file:\n\
             - notes: Take notes. Use when asked to \\u0022remember\\u0022. ({})\n\
             - pdf: Read \\u003cb\\u003ePDF\\u003c/b\\u003e files. ({})",
            file("notes"),
            file("pdf")
        )),
        "说明照模板转义：伪造不了标签"
    );
    assert_eq!(
        shelves(&skills),
        [skills[0].dir.clone(), skills[1].dir.clone()]
    );
}

/// 只许人点名用的（`disable-model-invocation`，施工 PT-2 下）不列：她自己不该挑它；文件夹照旧放开只读，人点名用了以后她读得到
/// 技能里写到的别的文件。全是这种的整块不放。
#[test]
fn skills_only_a_person_may_invoke_are_not_listed() {
    let mut manual = skill("release", "Cut a release.");
    manual.head.model_invocable = false;
    let skills = [skill("notes", "Take notes."), manual];
    let block = listing(&resources(), &[tool(LEGACY_READ)], &skills)
        .expect("读得出")
        .expect("有一个列得出");
    assert!(block.contains("- notes: "), "{block}");
    assert!(!block.contains("release"), "{block}");
    assert_eq!(shelves(&skills).len(), 2);
    assert_eq!(
        listing(&resources(), &[tool(LEGACY_READ)], &skills[1..]).expect("读得出"),
        None
    );
}

/// 声明了职能 `role` 的一件。
fn with_role(name: &str, role: Role) -> ToolEntry {
    ToolEntry {
        role: Some(role),
        ..tool(name)
    }
}

/// 读文件照职能认、不照名字（施工 XG-2 上，`64-工具职能.md` 第四节）：第三方的读文件工具叫什么都行；好几件都声明了的只看有没有。
#[test]
fn a_file_reader_is_found_by_its_role_not_its_name() {
    let skills = [skill("notes", "Take notes.")];
    let listed = |face: &[ToolEntry]| {
        listing(&resources(), face, &skills)
            .expect("读得出")
            .is_some()
    };
    assert!(
        listed(&[tool("shell"), with_role("open_file", Role::ReadFile)]),
        "第三方的读文件工具"
    );
    assert!(
        listed(&[
            with_role("read", Role::ReadFile),
            with_role("peek", Role::ReadFile)
        ]),
        "好几件只看有没有"
    );
    assert!(!listed(&[tool("shell")]), "没有读文件的");
}

/// XG-2 以前的快照一件都没写职能（第七节）：照名字 `read` 认，老会话的技能那一块照旧在，system 字节不变。
#[test]
fn an_old_snapshot_without_roles_still_finds_read_by_name() {
    let skills = [skill("notes", "Take notes.")];
    let listed = |face: &[ToolEntry]| {
        listing(&resources(), face, &skills)
            .expect("读得出")
            .is_some()
    };
    assert!(listed(&[tool("shell"), tool(LEGACY_READ)]));
    assert!(!listed(&[tool("shell"), tool("open_file")]));
}

#[test]
fn no_read_tool_or_no_skill_lists_nothing() {
    let skills = [skill("notes", "Take notes.")];
    let listed =
        |face: &[ToolEntry], skills: &[Skill]| listing(&resources(), face, skills).expect("读得出");
    assert_eq!(listed(&[tool("shell")], &skills), None, "没有 read 读不了");
    assert_eq!(listed(&[tool(LEGACY_READ)], &[]), None);
}

/// 放开只读的文件夹换成真实的位置（施工 X-10 下）：经链接给的照它指到的地方，权限策略、沙盒、认用过的技能都照真实的位置比
/// （macOS 上临时目录、数据根常在 `/var` 这个链接后面）。
#[cfg(unix)]
#[test]
fn shelves_are_real_places() {
    let base = std::env::temp_dir().join(format!("miyu-skills-shelves-{}", std::process::id()));
    if base.exists() {
        std::fs::remove_dir_all(&base).expect("删得了");
    }
    let real = base.join("real").join("notes");
    std::fs::create_dir_all(&real).expect("建得了");
    std::os::unix::fs::symlink(base.join("real"), base.join("link")).expect("建得了链接");
    let mut via = skill("notes", "Take notes.");
    via.dir = base.join("link").join("notes");
    let found = shelves(&[via]);
    let wanted = std::fs::canonicalize(&real).expect("在");
    std::fs::remove_dir_all(&base).expect("删得了");
    assert_eq!(found, [wanted]);
}

/// 换真实位置时加上的 `\\?\` 写给她看时去掉（施工 X-37：链接成的技能照真实的位置记）；Windows 上反斜杠再换成 `/`。
#[test]
fn a_verbatim_prefix_is_not_shown() {
    let windows = |text: &str| match cfg!(windows) {
        true => text.replace('\\', "/"),
        false => text.to_string(),
    };
    assert_eq!(
        path_text(Path::new(r"\\?\C:\skills\notes\SKILL.md")),
        windows(r"C:\skills\notes\SKILL.md")
    );
    assert_eq!(
        path_text(Path::new(r"\\?\UNC\host\share\notes\SKILL.md")),
        windows(r"\\host\share\notes\SKILL.md")
    );
    assert_eq!(path_text(Path::new("/data/notes")), "/data/notes");
}

#[test]
fn searching_only_includes_visible_skills_and_preserves_small_catalogs() {
    let mut skills: Vec<_> = (0..40)
        .map(|i| {
            skill(
                &format!("guide-{i}"),
                "Contains a guide and instructions for this topic.",
            )
        })
        .collect();
    skills[0].head.model_invocable = false;
    let face = [tool(LEGACY_READ)];
    let listed =
        |face: &[ToolEntry], skills: &[Skill], on| catalog(&resources(), face, skills, on).unwrap();
    assert!(listed(&face, &skills, false).search.is_none());
    assert!(listed(&face, &skills[..4], true).search.is_none());
    assert!(listed(&[tool("shell")], &skills, true).search.is_none());
    assert!(
        listed(&[tool(LEGACY_READ), tool("skill_search")], &skills, true)
            .search
            .is_none()
    );
    let result = listed(&face, &skills, true);
    assert!(result.block.as_deref().unwrap().starts_with("39 "));
    let search = result.search.unwrap();
    let bytes = serde_json::to_string(&search).unwrap();
    assert!(!bytes.contains("guide-0"));
    assert!(bytes.contains("guide-39"));
    skills[1].head.description = "A new topic".to_owned();
    assert_ne!(listed(&face, &skills, true).search, Some(search));
}

#[test]
fn repeated_skill_catalogs_pay_for_one_page_only_when_the_summaries_are_large() {
    let face = [tool(LEGACY_READ)];
    for (count, repeats, search) in [(5, 40, false), (6, 1, false), (6, 40, true)] {
        let skills: Vec<_> = (0..count)
            .map(|i| skill(&format!("guide-{i}"), &"topic ".repeat(repeats)))
            .collect();
        let listed = catalog(&resources(), &face, &skills, true).unwrap();
        assert_eq!(listed.search.is_some(), search, "{count} × {repeats}");
    }
}
