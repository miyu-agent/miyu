---
name: package-creator
description: "Write a Miyu package with scripts as new tools, or MCP servers. Use when asked to make a tool, a script or a package (写个工具、写脚本、做个包)."
metadata:
  display_name: Write a package
  display_name_zh: 写脚本和包
  display_name_ja: スクリプトとパッケージを書く
  summary: Turn scripts into tools in a package, check it, install it
  summary_zh: 把脚本做成工具放进包里，检查后装上
  summary_ja: スクリプトをツールにしてパッケージに入れ、確認してインストールします
---

# Write a package

A package folder in the workspace can carry skills (see skill-creator), scripts and MCP servers. Each script becomes one tool.

## Layout

```text
<package-id>/
├── package.toml
└── scripts/
    └── dice.py
```

```toml
[package]
name = { en = "Dice", zh = "掷骰子" }
```

The folder name is the package id. Do not put files straight into the Miyu data folder: install the package instead.

## A script

The tool name is the file name without its extension. The comment lines at the top describe it:

```python
#!/usr/bin/env python3
# Description: Roll dice and return each face and the total.
# Display name: Dice
# 显示名称：掷骰子
# Timeout: 30
# Parameters:
# {"type": "object", "properties": {"count": {"type": "integer"}, "sides": {"type": "integer"}}, "required": ["count", "sides"]}
import json, random, sys
args = json.load(sys.stdin)
faces = [random.randint(1, args["sides"]) for _ in range(args["count"])]
print(json.dumps({"faces": faces, "total": sum(faces)}))
```

- `Description`: English, one or two short sentences; it is sent with every request.
- `Parameters`: a JSON Schema object; it may span several comment lines. Leave it out for no parameters.
- `Timeout`: seconds, 60 if left out. `Display name`, `显示名称`, `描述` are for people.
- Arguments come as one JSON object on standard input. Standard output and error are the result; a non-zero exit code is an error.
- Keep its own files in `MIYU_STATE_DIR` (kept) or `MIYU_CACHE_DIR` (may be cleared): in read-only and group sessions it runs in a sandbox that blocks most other writes. Use only what the machine already has (python3, sh).
- Start with `#!`. Test it first: `echo '{"count": 2, "sides": 6}' | python3 scripts/dice.py`.

## MCP servers

Add one `[[mcp]]` table per server:

```toml
[[mcp]]
name = "files"
command = ["npx", "-y", "@modelcontextprotocol/server-filesystem", "/srv/notes"]
```

A package with MCP servers is installed turned off: after installing, run `miyu pkg enable <package-id>`.

## Check and install

Run these in a shell command:

1. `miyu pkg info ./<folder>`: lists the scripts it will add; anything under `skipped` will not load, fix it first.
2. `miyu pkg install ./<folder>`. The person is asked first. New tools appear from the next turn; until then, run the script itself.
3. To change it, edit the files and install the folder again. `miyu pkg remove <package-id>` takes it away.

## Publish

Publish from the package's own GitHub repository with the official pack workflow (`miyu-agent/packages/.github/workflows/pack.yml@main`) by pushing a `v<version>` tag. It uploads each `.miyu` with its `.miyu.json` metadata file. Never upload a `.miyu` by hand without it. Repositories outside the official list also need the `miyu-package` topic.

Slash commands, knowledge bases, personas and more: https://github.com/miyu-agent/miyu/blob/main/docs/en/dev/packages.md
