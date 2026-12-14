# 下一版发版说明的草稿

每一步合进 main 时在下面插一条（新的在最上面），发版那天整理成 Release 的说明。

## 改动

- Linux 上系统包管理器安装的软件包（如 `tui`、`webui`）在查找时始终以 `/usr/local/share:/usr/share` 兜底（仍受同前缀隔离约束），修复 kitty 等终端的 fish shell 集成在启动早期临时改写 `XDG_DATA_DIRS` 时 `miyu shellhook` 报未知命令并提示安装已装包的问题（#110）。
