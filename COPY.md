# ELYTerminal Copy Guide

Rules for every user-facing word: interface labels, error messages, GitHub replies, release notes, and update film subtitles.

## 1. Voice and Tone

### Both languages
- Facts only. Use short sentences, concrete verbs and nouns, and few adverbs.
- Cut hype and filler: no "seamlessly", "effortlessly", "powerful", "全新升级", or "极致体验".
- Keep it silent: no exclamation marks, no taglines, no onboarding tips, no unprompted badges.
- State verification limits plainly: name what was tested and what was not.
- Error messages name the owner or setting and what failed; never say "Something went wrong".
- Interface labels and buttons take no trailing period; full sentences do (`Not a Git repository.`).

### English
- Sentence case everywhere except menu bar items (`New Session`, `Toggle Full Screen`, `Reset Size`) and proper nouns (`ELYTerminal`, `Git`, `Option`, `CJK`, `Shell`).
- Present tense and active voice for behavior and fixes (`Ely hides when the window is minimized`).
- Prefer plain words over jargon (`Bigger`, `Smaller`, `Glide`, `Ask before a risky paste`).

### 简体中文
- Write plain, direct Chinese that reads like a developer wrote it, not translated marketing copy (`又能显示了`, `随包的`, `已修复`).
- Use full-width Chinese punctuation (`，`, `。`, `：`, `（#N）`, `、`, `…`), and put spaces between Chinese and Latin or digits in prose and subtitles.
- Keep established technical names in English (`ELYTerminal`, `Ely`, `Git`, `Shell`/`shell`, `Option`, `Alt`, `issue`, `PR`, `PATH`, `ConPTY`).

## 2. Persona

### Ely
- ELYTerminal's original mascot, peeking over the main window's top edge (or bottom edge when no room lies above).
- Her mood follows the shown session alone: calm (dozes after 5 minutes), working (eyes follow the lines, fingers tap), waiting on you (wide eyes, hop), error (brows up, a shake), finish (cheer, sparkles), press (wink, heart).
- She stays silent in the app: no speech bubbles, tips, or nudges. In update films she accompanies the feature quietly, never lecturing and never using cutesy filler.

### Project voice on GitHub
- Write as a direct maintainer talking to a peer: state the cause, the fix (or what did not reproduce), what was tested, and which version ships it.
- Skip corporate apologies, filler gratitude, and promises for unbuilt work. Keep an issue open until the version that fixes it ships.

## 3. Glossary

Keep existing interface pairs exact; do not rename them.

- **Menu bar & window**: Settings… = 设置… · Quit ELYTerminal = 退出 ELYTerminal · New Session = 新建会话 · Close Session = 关闭会话 · Edit = 编辑 · Copy = 拷贝 · Paste = 粘贴 · Select All = 全选 · Find = 查找 · Clear = 清屏 · View = 显示 · Toggle Sessions = 显示或隐藏会话 · Toggle Right Panel = 显示或隐藏右侧面板 · Bigger = 放大 · Smaller = 缩小 · Reset Size = 重置大小 · Toggle Full Screen = 切换全屏 · Window = 窗口 · Minimize = 最小化 · Zoom = 缩放
- **Settings — Interface & Theme**: Settings = 设置 · Appearance = 外观 · Terminal = 终端 · Language = 语言 · Interface = 界面 · Interface font = 界面字体 · Theme = 主题 · Light = 浅色 · Dark = 深色 · New theme = 新建主题 · Delete theme = 删除主题
- **Settings — Font, Cursor & Background**: Font = 字体 · Fallbacks = 后备字体 · CJK font = 中日韩字体 · Antialiasing = 抗锯齿 · Size = 大小 · Weight = 字重 · Line height = 行高 · Ligatures = 连字 · Cursor = 光标 · Glide = 平滑移动 · Background opacity = 背景不透明度 · Background blur = 背景模糊 · Backdrop = 背景材质 · Acrylic = 亚克力 · Mica = 云母 · Background image = 背景图片 · Picture scope = 图片范围 · Selection = 选区
- **Settings — Shell, Profiles & Behavior**: Shell = Shell · Login shell = 登录 shell · Profiles = 配置文件 · Add profile = 添加配置文件 · Start in = 起始位置 · Home = 主目录 · Scrollback lines = 回滚行数 · Option as Alt = Option 键作为 Alt · Natural text editing = 自然文本编辑 · Copy on select = 选中即拷贝 · Right click pastes = 右键粘贴 · Ask before a risky paste = 危险粘贴前确认 · Restore sessions = 恢复会话 · Drag sessions to reorder = 拖动会话以排序 · Session menu = 会话菜单 · Files menu = 文件菜单
- **Settings — Ely, System & Updates**: Ely = Ely · Peek low = 缩头探出 · Command line control = 命令行控制 · Explorer menu = 资源管理器菜单 · Open in ELYTerminal = 在 ELYTerminal 中打开 · Default terminal = 默认终端 · Make default = 设为默认 · Updates = 更新 · Check now = 立即检查 · Update = 更新 · Restart = 重启 · Shortcuts = 快捷键
- **Sessions, panes & commands**: Sessions = 会话 · New session = 新建会话 · Close session = 关闭会话 · New group = 新建分组 · Duplicate session = 复制会话 · Rename session = 重命名会话 · Split right = 向右分屏 · Split down = 向下分屏 · Next pane = 下一个窗格 · Previous pane = 上一个窗格 · Reset input modes = 重置输入模式 · Pin to sessions column = 固定到会话栏 · Unpin from sessions column = 从会话栏取消固定 · Previous prompt = 上一个提示符 · Next prompt = 下一个提示符 · Commands = 命令
- **Git & Files**: Git = Git · Files = 文件 · New session here = 在此新建会话 · Copy path = 复制路径 · Not a Git repository. = 不是 Git 仓库。 · Commits = 提交 · Discard = 丢弃
- **Status, notifications & dialogs**: Idle = 空闲 · Working = 工作中 · Waiting = 等待中 · Done = 完成 · Error = 错误 · Command finished = 命令已完成 · Command exited with {code} = 命令以 {code} 退出 · ELYTerminal could not start = ELYTerminal 无法启动 · Deny = 拒绝 · Allow for this session = 本会话内允许 · Allow = 允许 · Cancel = 取消 · Remove = 移除 · Paste {count} lines? = 粘贴 {count} 行？ · {count} running = {count} 个程序在运行 · Close anyway = 仍要关闭
- **Release notes & replies**: issue = issue · release = 发布版本 · draft = 草稿 · pull request = PR · release notes = 更新日志 · session = 会话 · pane = 窗格 · shell = shell · default shell = 默认 shell · profile = 配置文件 · scrollback = 回滚历史 · shortcut = 快捷键 · title bar = 标题栏 · sessions column = 会话栏 · right panel = 右侧面板 · main window = 主窗口 · settings window = 设置窗口 · working directory = 工作目录 · notification = 通知 · bundled = 随包 · installer = 安装程序

## 4. Formats

### Release notes
- Order: full English block first, then full Chinese block.
- Headings: `Added:` and `Fixed:` in English; `新增：` and `修复：` in Chinese. Omit empty headings.
- One bullet per change, leading with the user-visible result or platform prefix (`Linux X11:`). Add the cause after a colon if helpful, and a second sentence naming what was not tested when verification was partial.
- Cite issues at the end of the sentence: `(#N).` in English, `（#N）。` in Chinese.
- End each block with a thanks line when users filed issues or PRs: `Thanks to @a and @b for the reports.` / `感谢 @a、@b 的反馈。`

```markdown
Fixed:
- Linux X11: Ely hides when the window is minimized under GNOME (#125). Tested under Xvfb with the property GNOME sets; GNOME itself was not run.

修复：
- Linux X11：GNOME 下最小化窗口时 Ely 会一并隐藏（#125）。已在 Xvfb 下用 GNOME 设置的属性验证，未在 GNOME 本身运行。
感谢 @a、@b 的反馈。
```

### Issue replies
- Match the language of the issue.
- One to three short sentences: (1) cause or repro status, (2) what changed and how it behaves now, (3) the version that ships the fix (and target date if known), noting the issue stays open until release.

### Update film subtitles
- One idea per caption, action then visible result, bilingual (`中文 / English`).
- Length caps: Chinese at most 20 characters; English at most 52 characters (counting spaces and punctuation).
- Example: `感谢每一位提出 issue 的朋友 / Thanks to everyone who filed an issue`
