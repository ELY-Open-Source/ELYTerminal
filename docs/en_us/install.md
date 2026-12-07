# Linux

English / [中文](../zh_cn/install.md)

Replace `VERSION` with the release's version. Linux builds need glibc 2.35 or
later, an X11 or Wayland desktop and working graphics drivers. Native packages
install the runtime libraries, desktop entry and icon through the package manager.
The formats below can be built with `scripts/linux-packages.sh`. Use the assets
actually listed for your selected release; packaging CI artifacts are separate
downloads.

On Ubuntu 22.04, Ubuntu 24.04 or Debian 12:

```sh
sudo apt install ./elyterminal_VERSION_amd64.deb
```

On Fedora 43:

```sh
sudo dnf install ./elyterminal-VERSION-1.x86_64.rpm
```

Install a newer package the same way to update. To remove it, use
`sudo apt remove elyterminal` or `sudo dnf remove elyterminal`.
Package operations leave `~/.config/ELYTerminal` alone.

The DEB registers ELYTerminal as an `x-terminal-emulator` alternative; the RPM,
tarball and AppImage do not. Choose it with:

```sh
sudo update-alternatives --config x-terminal-emulator
```

For desktops and extensions that still read GNOME's terminal keys (GNOME 42 and
later ignore them for their own apps):

```sh
gsettings set org.gnome.desktop.default-applications.terminal exec elyterminal
gsettings set org.gnome.desktop.default-applications.terminal exec-arg '-e'
```

A desktop's Open in Terminal that reads them then opens ELYTerminal in that
folder, since it takes `--working-directory=FOLDER`. Nautilus' own Open in Terminal entry
belongs to GNOME Terminal; an extension such as `nautilus-open-any-terminal`
can open ELYTerminal there instead.

The AppImage runs without a system installation:

```sh
chmod +x ELYTerminal-VERSION-linux-x86_64.AppImage
./ELYTerminal-VERSION-linux-x86_64.AppImage
```

It bundles the keyboard libraries, but uses the host's glibc, X11/Wayland and
graphics libraries, and installed fonts. Install `git`, `curl` and `xdg-utils`
on the host for Git, update checks and desktop links. Without FUSE, run
`./ELYTerminal-VERSION-linux-x86_64.AppImage --appimage-extract-and-run`.
Replace the file to update; delete it to uninstall. Other distributions and
Wayland desktops need testing with their own graphics stack.

The tarball remains available. Install libxkbcommon, libxkbcommon-x11, libxcb,
the desktop's runtime libraries and the tools above first:

```sh
tar -xzf ELYTerminal-VERSION-linux-x86_64.tar.gz
cd ELYTerminal-VERSION-linux-x86_64
install -Dm755 elyterminal -t ~/.local/bin
install -Dm644 com.zacharyzhang.elyterminal.desktop -t ~/.local/share/applications
install -Dm644 com.zacharyzhang.elyterminal.svg -t ~/.local/share/icons/hicolor/scalable/apps
install -Dm644 elyterminal.1.gz -t ~/.local/share/man/man1
```

The desktop entry runs `elyterminal`, so `~/.local/bin` must be on `PATH`.
Repeat these commands with a newer tarball to update. To uninstall, remove
the four installed files; settings stay in the config folder.

# Windows

Windows 10 or later, x86_64, or Windows 11 on ARM64. Run
`ELYTerminal-VERSION-windows-x86_64-setup.exe`, or `-windows-aarch64-setup.exe`: it installs for your account alone, under
`%LOCALAPPDATA%\Programs\ELYTerminal` unless you choose elsewhere, adds a Start menu entry, and uninstalls from Settings › Apps, your settings kept. Or unzip
`ELYTerminal-VERSION-windows-x86_64.zip`, or `-windows-aarch64.zip`, anywhere and run `elyterminal.exe`; keep `conpty.dll`, `OpenConsole.exe` and `OpenConsoleProxy.dll`
beside it. Settings › General › Explorer menu adds Open in ELYTerminal to a
folder's right-click menu. With winget, once Microsoft's catalog holds it:

```powershell
winget install ELYOpenSource.ELYTerminal
```

The build is not code-signed, so two different Windows guards may speak:

- **SmartScreen**, "Windows protected your PC", judges a download by its
  reputation, not its contents. Check the file's SHA-256 against the release
  page (`Get-FileHash FILE`), then press More info, then Run anyway.
- **Microsoft Defender**, a detection such as `Trojan:Script/Wacatac.C!ml`,
  is a malware verdict. The `!ml` names a machine-learning guess, which often
  goes away after a definitions update. Do not turn off protection or add an
  exclusion. In a PowerShell run as administrator, update Defender
  (`Update-MpSignature`), download again, check the SHA-256, and scan it
  (`& "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -Scan -ScanType 3 -File FILE`). If it is
  still flagged, report it as a false positive at
  <https://www.microsoft.com/wdsi/filesubmission> and open an issue with the
  detection name, the definitions version and the hash.

The zip holds only `elyterminal.exe`, `LICENSE-conpty`, and Microsoft's signed
`conpty.dll` and `OpenConsole.exe` from NuGet's
`Microsoft.Windows.Console.ConPTY`, and `OpenConsoleProxy.dll` from Windows
Terminal 1.25.3131.0's MIT zips.

# A start that fails

A start that fails, a settings file it cannot read among them, shows the error
in a dialog and quits when you answer it. A settings file a newer version wrote
stops an older one, and the dialog names the field the older one does not know.
To go back, remove that field from `settings.json`, or move the file away to
start from the defaults. The file lies in `~/Library/Application Support/ELYTerminal`
on macOS, `%APPDATA%\ELYTerminal` on Windows and `$XDG_CONFIG_HOME/ELYTerminal` on Linux, `~/.config/ELYTerminal` while that is unset.

# Portable data folder

Create an empty folder named `data` beside the executable's real path, symlinks resolved (in the unpacked Windows zip or Linux tarball, or beside `ELYTerminal.app` on macOS, not inside it), and copy your `settings.json` into it if you want to keep existing settings. A `data` folder beside a Linux `.AppImage` is not read; use the unpacked tarball instead. When `data` is present, ELYTerminal keeps `settings.json`, saved sessions and its shell-integration scripts there instead of in the platform's config and data folders. The control file stays in the platform's config folder (it holds a token for this computer only), the update download cache stays in the platform's cache folder, and other programs' files and Windows registry entries stay where they are. ELYTerminal never creates `data` and takes no setting or command-line flag for it. If `data` is removed while the app runs, ELYTerminal does not create it again and saving fails with an error naming the folder; close the app before removing `data` to return to the platform's folders.
