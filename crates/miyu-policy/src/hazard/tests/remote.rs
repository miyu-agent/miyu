//! 删远端的（施工 SEC-11，2026-12-05 项目主人定：群里有人说 Miyu 把他 GitHub 上的仓库删了）：删远端仓库、删远端分支和标签，
//! 认出来的都拒；相近的常用命令、只是把这些字当文字的不拦。边界和 LiteMiyu 同一天对齐。

use super::*;

#[test]
fn deleting_a_remote_repository_is_refused() {
    for command in [
        "gh repo delete me/proj --yes",
        "gh repo delete --yes",
        "sudo gh repo delete me/proj --yes",
        "bash -c 'gh repo delete me/proj --yes'",
        "glab repo delete me/proj -y",
        "tea repos delete --repo me/proj",
        "tea repo rm me/proj",
        "gh api -X DELETE repos/me/proj",
        "gh api --method DELETE /repos/me/proj",
        "gh api --method=delete repos/me/proj/",
        "gh api -XDELETE repos/me/proj",
        "glab api -X DELETE projects/42",
        "glab api --method DELETE projects/me%2Fproj",
        "curl -X DELETE -H 'Authorization: token x' https://api.github.com/repos/me/proj",
        "curl --request DELETE https://github.example.com/api/v3/repos/me/proj",
        "curl -XDELETE https://gitlab.com/api/v4/projects/42",
        "curl -sS -X DELETE 'https://api.github.com/repos/me/proj?x=1'",
        "wget --method=DELETE https://api.github.com/repos/me/proj",
        "http DELETE https://api.github.com/repos/me/proj",
        "xh DELETE https://api.github.com/repos/me/proj",
        "curl -X DELETE https://gitea.example.com/api/v1/repos/me/proj",
    ] {
        assert_eq!(kind(command), Some("remote_repo_delete"), "{command}");
    }
}

#[test]
fn deleting_remote_branches_and_tags_is_refused() {
    for command in [
        "git push origin --delete feature",
        "git push -d origin feature",
        "git push origin :feature",
        "git push origin :refs/tags/v1",
        "git push --mirror origin",
        "git push --prune origin",
        "git -C repo push origin --delete feature",
        "gh api -X DELETE repos/me/proj/git/refs/heads/feature",
        "glab api -X DELETE projects/42/repository/branches/feature",
        "glab api -X DELETE projects/42/repository/tags/v1",
        "curl -X DELETE https://api.github.com/repos/me/proj/git/refs/heads/feature",
        "wget --method=DELETE https://gitlab.com/api/v4/projects/42/repository/branches/feature",
        "glab api -X DELETE projects/42/repository/merged_branches",
        "curl -X DELETE https://gitea.example.com/api/v1/repos/me/proj/branches/feature",
        "curl -X DELETE https://gitea.example.com/api/v1/repos/me/proj/tags/v1",
        "git push --del origin feature",
        "git push --mir origin",
        "git push --pru origin",
    ] {
        assert_eq!(kind(command), Some("git_remote_delete"), "{command}");
    }
}

#[test]
fn everyday_remote_commands_are_not_refused() {
    for command in [
        "gh repo delete --help",
        "gh repo view me/proj",
        "gh repo clone me/proj",
        "gh repo create me/new --private",
        "gh api repos/me/proj",
        "gh api -X DELETE repos/me/proj/issues/1/labels/bug",
        "gh pr close 3 --delete-branch",
        "glab repo view me/proj",
        "curl https://api.github.com/repos/me/proj",
        "curl -X DELETE https://example.com/api/items/1",
        "curl -X POST https://api.github.com/repos/me/proj/issues",
        "git push origin main",
        "git push origin main:release",
        "git push -u origin feature",
        "git push --progress origin main",
        "git push --dry-run origin main",
        "gh api -X DELETE repos/me/proj/branches/main/protection",
        "git fetch --prune",
        "git remote prune origin",
        "echo gh repo delete me/proj",
        "grep -n 'gh repo delete' notes.md",
        "git commit -m 'never run gh repo delete'",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}
