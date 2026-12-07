# Linux

[English](../en_us/install.md) / 中文

把 `VERSION` 换成该发行版的版本号。Linux 构建需要 glibc 2.35 或
更高、X11 或 Wayland 桌面，以及可用的图形驱动。系统软件包通过包管理器
安装运行库、桌面项和图标。下列格式可用
`scripts/linux-packages.sh` 构建。请用所选发行版实际列出的资源；
打包 CI 的产物是另外的下载。

在 Ubuntu 22.04、Ubuntu 24.04 或 Debian 12 上：

```sh
sudo apt install ./elyterminal_VERSION_amd64.deb
```

在 Fedora 43 上：

```sh
sudo dnf install ./elyterminal-VERSION-1.x86_64.rpm
```

更新时用同样方式安装更新的软件包。卸载用
`sudo apt remove elyterminal` 或 `sudo dnf remove elyterminal`。
软件包操作不会动 `~/.config/ELYTerminal`。

DEB 注册 `x-terminal-emulator`，用 `sudo update-alternatives --config x-terminal-emulator` 选择（RPM、压缩包、AppImage 不注册）。

对仍读取 GNOME 终端键的桌面和扩展（GNOME 42 及以后自带应用忽略）：

```sh
gsettings set org.gnome.desktop.default-applications.terminal exec elyterminal
gsettings set org.gnome.desktop.default-applications.terminal exec-arg '-e'
```

读取它们的桌面「在终端中打开」会在该目录启动它。Nautilus 自带项属 GNOME Terminal，可用 nautilus-open-any-terminal 等扩展打开。

AppImage 无需系统安装即可运行：

```sh
chmod +x ELYTerminal-VERSION-linux-x86_64.AppImage
./ELYTerminal-VERSION-linux-x86_64.AppImage
```

它自带键盘库，但使用主机的 glibc、X11/Wayland、
图形库和已安装的字体。主机上需安装 `git`、`curl` 和 `xdg-utils`，
才能用 Git、检查更新和打开桌面链接。没有 FUSE 时，运行
`./ELYTerminal-VERSION-linux-x86_64.AppImage --appimage-extract-and-run`。
更新则替换该文件；卸载则删除它。其他发行版和
Wayland 桌面需在各自的图形栈上试过。

压缩包仍可用。先安装 libxkbcommon、libxkbcommon-x11、libxcb、
桌面的运行库和上面那些工具：

```sh
tar -xzf ELYTerminal-VERSION-linux-x86_64.tar.gz
cd ELYTerminal-VERSION-linux-x86_64
install -Dm755 elyterminal -t ~/.local/bin
install -Dm644 com.zacharyzhang.elyterminal.desktop -t ~/.local/share/applications
install -Dm644 com.zacharyzhang.elyterminal.svg -t ~/.local/share/icons/hicolor/scalable/apps
install -Dm644 elyterminal.1.gz -t ~/.local/share/man/man1
```

桌面项运行 `elyterminal`，所以 `~/.local/bin` 必须在 `PATH` 上。
用更新的压缩包再跑一遍这些命令即可更新。卸载则删掉
这四个已安装的文件；设置仍留在配置文件夹里。

# Windows

Windows 10 或更高，x86_64；或 ARM64 上的 Windows 11。运行
`ELYTerminal-VERSION-windows-x86_64-setup.exe`（ARM64 用 `-windows-aarch64-setup.exe`）：它只为当前账户安装，默认装到
`%LOCALAPPDATA%\Programs\ELYTerminal`，添加开始菜单项，可在 设置 › 应用 中卸载，设置文件保留。或者把
`ELYTerminal-VERSION-windows-x86_64.zip`（ARM64 用 `-windows-aarch64.zip`）解压到任意位置，运行 `elyterminal.exe`；`conpty.dll`、`OpenConsole.exe` 和 `OpenConsoleProxy.dll`
须留在它旁边。设置 › 通用 › 资源管理器菜单 可在文件夹的右键菜单中加入
“在 ELYTerminal 中打开”。微软的目录收录后也可用 winget：

```powershell
winget install ELYOpenSource.ELYTerminal
```

构建未做代码签名，所以 Windows 可能有两种不同的拦截：

- **SmartScreen**，“Windows 已保护你的电脑”，依据下载的信誉而非内容判断。
  先用 `Get-FileHash FILE` 核对文件的 SHA-256 与发行页一致，再点按
  “更多信息”，然后“仍要运行”。
- **Microsoft Defender**，如 `Trojan:Script/Wacatac.C!ml` 这样的检测，
  是恶意软件判定。`!ml` 表示机器学习的推测，病毒库更新后常会消失。
  不要关闭防护，也不要添加排除项。在以管理员身份运行的 PowerShell 中先更新 Defender
  （`Update-MpSignature`），重新下载，核对 SHA-256，再扫描
  （`& "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -Scan -ScanType 3 -File FILE`）。
  若仍报警，请在 <https://www.microsoft.com/wdsi/filesubmission> 提交误报，
  并开一个 issue，写明检测名称、病毒库版本和哈希。

zip 里只有 `elyterminal.exe`、`LICENSE-conpty`，以及来自 NuGet
`Microsoft.Windows.Console.ConPTY` 的微软签名 `conpty.dll` 和 `OpenConsole.exe`，以及来自 Windows Terminal 1.25.3131.0 MIT zip 的 `OpenConsoleProxy.dll`。

# 启动失败

启动失败时（包括读不了设置文件），错误显示在对话框里，回答后退出。新版本写下的
设置文件会让旧版本无法启动，对话框会指出旧版本不认识的字段。要回退，从
`settings.json` 删去该字段，或把文件移走，以默认设置启动。文件位于 macOS 的
`~/Library/Application Support/ELYTerminal`、Windows 的 `%APPDATA%\ELYTerminal`、
Linux 的 `$XDG_CONFIG_HOME/ELYTerminal`（未设置时为 `~/.config/ELYTerminal`）。

# 便携数据文件夹

在可执行文件的实际路径旁（解析符号链接后，例如解压后的 Windows zip 或 Linux 压缩包目录里，或在 macOS 上 `ELYTerminal.app` 旁边，而非其内部）新建一个名为 `data` 的空文件夹；如需保留原有设置，把现有的 `settings.json` 复制进去即可。放在 Linux `.AppImage` 文件旁的 `data` 文件夹不会被读取，请改用解压后的压缩包。检测到 `data` 文件夹时，ELYTerminal 会把 `settings.json`、保存的会话和 shell 集成脚本放在其中，而非平台的配置和数据文件夹。命令行控制文件留在平台的配置文件夹里（它存有仅用于本机的令牌），更新的下载缓存仍留在平台的缓存文件夹里，其他程序的文件和 Windows 注册表项也保持原位。ELYTerminal 不会自动创建 `data`，也没有对应的设置项或命令行参数。如果在应用运行时删掉 `data`，应用不会重新创建它，保存时会报错并指出该文件夹；要回到平台默认目录，请先关闭应用再移除 `data`。
