# Troubleshooting and recovery

## The program will not start

- Do not run it as administrator; it does not help.
- On a machine with no usable graphics, the program falls back instead of failing. If a start-up message appears, copy the problem report (below).
- To start with clean settings without touching your real ones, run `kopercad.exe --profile-dir C:\Users\you\kopercad-test` (a new empty folder).
- Windows may say "Windows protected your PC" the first time because the program is not code-signed yet. Choose More info, then Run anyway.
- **A company PC blocks it** (AppLocker, Smart App Control, or a rule against new programs in your profile): use the portable zip instead of the installer. Unzip it into a folder you can write to (right-click the zip, Properties, tick Unblock first) and start `run.cmd`. IT can allow `%LOCALAPPDATA%\Programs\KoperCAD` for the installed version, or the folder you unzipped to.
- **Controlled folder access** (Windows Security > Ransomware protection) can stop KoperCAD saving into Documents or Desktop with no message from the program. Allow `kopercad.exe` through it, or save into a folder it does not protect.
- **OneDrive, other sync folders and network shares**: keep projects on a local disk. A project is a SQLite file; a sync client or a share can lock or half-copy it while it is open. This includes Documents when OneDrive Known Folder Move is on. Copy finished work to the share or sync folder.
- **Moving to another PC or a roaming profile**: copy `%APPDATA%\KoperCAD` (settings, parts catalogue, key map, templates) and your project files. Logs and recovery files stay on the PC.
- The installer could not close a running KoperCAD (PowerShell blocked): close KoperCAD yourself, then choose Retry in the installer.

## Getting your work back

1. **After a crash or power cut**, start KoperCAD again. It offers the recovered work. Your `.kopercad` file is only changed by Ctrl+S, so it still holds your last save.
2. **A mistake you saved**: Ctrl+Z goes back through the whole session. A revision (File > Revisions) is a snapshot you can compare with and restore a page from.
3. **A damaged file**: open it as usual. The program salvages the readable objects into `<name>.recovered.kopercad`, opens that copy and asks you to check every page.
4. **The file is from a newer version**: install the newer build. The older program refuses it, untouched.

## Something looks wrong

| You see | Likely cause |
| --- | --- |
| A key does nothing | Letter keys work only on the drawing; click it first. A text box has the focus when you are typing. |
| A command is grey | It needs something (a project, a selection). Hover for the reason, or search it with **Ctrl+K**. |
| Wire lengths with ~ | The cabinet is not laid out and routed yet. See [Model or exact?](numbers.md#wire-lengths) |
| A part has no weight or price | The part data did not have it. |
| Heat shows `stalled` | The solver stopped early; the result is marked. Run again or refine. |
| Chinese, Japanese or Korean text shows as boxes | The program ships only Latin fonts. Put a CJK font (`.ttf`, `.otf`, `.ttc`) in `%APPDATA%\KoperCAD\fonts`, or run `scripts\install-font-pack.ps1` once (it downloads Noto Sans SC, SIL Open Font License), then restart. PDFs from the app and from `kopercad-cli` use the same folder. |
| Hebrew text shows as boxes, in the program or in a PDF | The same folder: Noto Sans SC has no Hebrew. Run `scripts\install-font-pack.ps1 -Pack Hebrew` (Noto Sans Hebrew, SIL Open Font License; `-Pack All` installs every pack: Chinese, Japanese and Korean, Hebrew, Arabic and Emoji), or put any Hebrew `.ttf` in the folder, then restart. In a PDF, Hebrew points and Arabic vowel signs are centred over their letters, which is an approximation of the font's own placement and can look slightly off. A PDF line that mixes scripts, such as Latin with Hebrew or an emoji, is set in each font that has the letters. The Hebrew download address has not yet been tried from a Windows machine. |
| Emoji or symbols show as boxes, in the program or in a PDF | The program ships only Latin fonts. Run `scripts\install-font-pack.ps1 -Pack Emoji` (Noto Emoji, SIL Open Font License), or put any one-colour symbol `.ttf` in the folder, then restart. Emoji print in one colour; colour emoji fonts are not supported, and a joined emoji such as a family prints as its separate pictures side by side. The download address has not yet been tried from a Windows machine. |
| Arabic text shows as boxes, or as separate letters, in a PDF | The program ships only Latin fonts. Run `scripts\install-font-pack.ps1 -Pack Arabic` (Noto Sans Arabic, SIL Open Font License) or put an Arabic `.ttf` in the folder, then restart. PDFs join the letters and read right to left; the font needs the Arabic presentation forms (Noto Sans Arabic has them), otherwise the letters stay separate. The program window itself does not join Arabic letters yet. The download address has not yet been tried from a Windows machine. |
| Text is cut at a small window | Maximise the window; 1366 x 768 is the smallest tested size. |

## Report a problem

Help > **Copy problem report** copies the version, build, system, graphics card and the last lines of the log to the clipboard. Nothing is sent anywhere. Paste it into your message with what you did, what you expected and what happened. After a crash the program offers to open the crash report; Help > **Open log folder** has it.
