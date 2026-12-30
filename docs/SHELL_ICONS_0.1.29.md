# Windows shell icons — 0.1.29

The installed 0.1.28 executable already contained the current grayscale icon (all resource frames matched `assets/rustcord.ico`), but desktop/Start shortcuts still used the unchanged `rustcord.exe,0` location. Explorer continued to display its old cached R.

Installer writes the current ICO alongside the executable as `rustcord-icon-<content hash>.ico`. New/recreated shortcuts and the Apps DisplayIcon use that file. A changed image therefore has a new path, independent of the executable path's icon cache. Notify the shell of each changed shortcut/executable with SHChangeNotify UPDATEITEM; do not clear global caches or restart Explorer. Uninstaller removes the current standalone icon. Storage/account identity is unchanged.

The existing real desktop and Start shortcuts were backed up and repaired in place, preserving their target/arguments/working directory. Their icon properties were read back and the installed icon bytes verified. The Apps icon was updated too. No Rustcord process or Explorer process was stopped. There was no Rustcord pinned taskbar shortcut at inspection time.

Verification: installer tests cover serialized shortcut icon path/index using IShellLinkW, the installed ICO bytes, and uninstall registry values. Isolated install/uninstall checks the packaged executable hash and icon cleanup. Desktop/taskbar pixels were not directly inspected; a running window may need reopening to pick up an old shell-cached icon.
