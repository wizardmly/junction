# IntelliJ Platform keymaps

The XML files here are the IntelliJ Platform's bundled keymaps, copied
unchanged from JetBrains' intellij-community repository
(https://github.com/JetBrains/intellij-community) and renamed:

| File | IntelliJ keymap | Source |
|---|---|---|
| default.xml | `$default` (Windows) | master, platform/platform-resources/src/keymaps |
| xwin.xml | Default for XWin | master |
| gnome.xml | Default for GNOME | master |
| kde.xml | Default for KDE | master |
| macos.xml | Mac OS X 10.5+ (macOS) | master |
| mac-classic.xml | Mac OS X (IntelliJ IDEA Classic) | master |
| macos-system.xml | macOS System Shortcuts | master |
| emacs.xml | Emacs | master |
| sublime.xml | Sublime Text | master |
| sublime-mac.xml | Sublime Text (Mac OS X) | master |
| eclipse.xml | Eclipse | tag idea/223.8836.41 (later moved to a plugin) |
| eclipse-mac.xml | Eclipse (Mac OS X) | tag idea/223.8836.41 |
| netbeans.xml | NetBeans 6.5 | tag idea/223.8836.41 |
| visual-studio.xml | Visual Studio | tag idea/223.8836.41 |

Copyright 2000-2026 JetBrains s.r.o. and contributors.
Licensed under the Apache License, Version 2.0:
https://www.apache.org/licenses/LICENSE-2.0

`src/domain/keymap.rs` reads them as IntelliJ's `KeymapImpl` does: a keymap's
own `<action>` replaces its parent's shortcuts for that action, and keymaps
whose name starts with "Mac OS X" swap Ctrl and Meta in what they inherit
from `$default` (`MacOSDefaultKeymap`).
