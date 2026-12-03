# 快捷键

[English](../en_us/keys.md) / 中文

设置 › 快捷键 列出全部快捷键，按本平台的绑定，并且都可以更改：点「更改」后按下的第一个键即为该命令的新快捷键，Esc 保留原键，退格键让该命令不带快捷键，改过的命令旁边的箭头可恢复原有按键。`settings.json` 里的 `shortcuts` 保存同样的内容，按命令列出按键，例如 `"shortcuts": {"clear": ["ctrl-alt-l"]}`。把某个键分配给一个命令时，它会从另一个命令的原有按键中让出。Tab、Shift-Tab、F6 和 Shift-F6 不能被占用：它们用于移动焦点，在终端里则交给程序。会话栏底部排在固定按钮之前的「命令」按钮打开命令面板，列出所有命令及其全部快捷键（查找和设置自身的命令仅在各自打开时显示，不列出「打开命令面板」）；输入即可搜索，按回车或点按运行。在快捷键里固定命令（查找自身和关闭设置除外）会在会话栏底部按顺序显示对应按钮，点按在当前窗格运行，取消固定则移除；`settings.json` 用 `pinned` 保存，例如 `"pinned": ["split_right", "clear"]`。

| | macOS | Windows 和 Linux |
|---|---|---|
| 新建会话 | Cmd-T | Ctrl-Shift-T |
| 关闭窗格，最后一个窗格关闭会话 | Cmd-W | Ctrl-Shift-W |
| 向右拆分、向下拆分 | Cmd-D、Cmd-Shift-D | Ctrl-Shift-E、Ctrl-Shift-O |
| 下一个、上一个窗格 | Cmd-]、Cmd-[ | Ctrl-Shift-N、Ctrl-Shift-P |
| 窗格左移、右移、上移、下移 | Cmd-Option-方向键 | Ctrl-Shift-Alt-方向键 |
| 会话 1 到 8、最后一个 | Cmd-1 到 Cmd-8、Cmd-9 | Alt-1 到 Alt-8、Alt-9 |
| 下一个、上一个会话 | Ctrl-Tab、Ctrl-Shift-Tab | Ctrl-Tab、Ctrl-Shift-Tab |
| 会话栏 | Cmd-B | Ctrl-Shift-B |
| 右侧栏 | Cmd-Alt-B | Ctrl-Shift-Alt-B |
| 拷贝、粘贴 | Cmd-C、Cmd-V | Ctrl-Shift-C、Ctrl-Shift-V；在 Windows 上 Ctrl-V 也粘贴，Ctrl-Insert 拷贝、Shift-Insert 粘贴 |
| 拷贝选中文字，没有选中时粘贴 | 右键，需打开设置 › 通用 › 高级 › 右键粘贴 | 右键，需打开同一开关；Windows 上默认打开 |
| 全选 | Cmd-A | Ctrl-Shift-A |
| 查找 | Cmd-F | Ctrl-Shift-F |
| 清空历史和提示符以上的屏幕 | Cmd-K | Ctrl-Shift-K；在 Windows 上只清空历史 |
| 重置输入模式 | Cmd-R | Ctrl-Shift-R；不再作为 Ctrl-R 交给 shell |
| 放大、缩小、重置大小 | Cmd-=、Cmd-minus、Cmd-0；Ctrl 加滚轮 | Ctrl-=、Ctrl-minus、Ctrl-0；Ctrl 加滚轮 |
| 打开链接（指针在上面时显示下划线） | Cmd-点按 | Ctrl-点按 |
| 全屏 | Ctrl-Cmd-F | F11 |
| 命令面板 | Cmd-Shift-P | Ctrl-Shift-Space |
| 设置 | Cmd-, | Ctrl-, |
| 最小化 | Cmd-M | |
| 退出 | Cmd-Q | Ctrl-Shift-Q |
