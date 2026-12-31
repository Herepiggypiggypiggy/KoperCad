; Inno Setup script for the KoperCAD Windows installer. (This file keeps its
; novoelectric name; the exe is kopercad.exe.)
;
; Build locally (after `cargo build --release -p novo-app`):
;   iscc /DAppVersion=0.1.0 packaging\windows\novoelectric.iss
; The installer is written to dist\.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

#define AppName "KoperCAD"
#define AppMaker "KoperVonk"
#define OldAppName "NovoElectric"
#define AppExe "kopercad.exe"
#define RepoRoot "..\.."

[Setup]
AppId={{AEB465B9-04F0-475B-AD7F-091D638587B5}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppMaker}
AppPublisherURL=https://github.com/Herepiggypiggypiggy/kopercad
AppSupportURL=https://github.com/Herepiggypiggypiggy/kopercad/issues
AppUpdatesURL=https://github.com/Herepiggypiggypiggy/kopercad/releases
; An update over a running copy closes it instead of failing on a locked exe.
CloseApplications=yes
RestartApplications=no
; Strictly per-user: no admin rights are ever requested, everything goes to
; %LOCALAPPDATA% and HKCU.
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; A per-user install always goes to the user's own folder.
DisableDirPage=yes
PrivilegesRequired=lowest
UsedUserAreasWarning=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#RepoRoot}\dist
OutputBaseFilename=KoperCAD-{#AppVersion}-setup
SetupIconFile={#RepoRoot}\assets\branding\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate"; Description: "Open .kopercad (and older .novo) project files with {#AppName}"; GroupDescription: "File types:"

[Files]
Source: "{#RepoRoot}\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\target\release\kopercad-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\docs\TESTER-README.md"; DestDir: "{app}"; DestName: "README.md"; Flags: ignoreversion
Source: "{#RepoRoot}\RELEASE_NOTES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
; The licence files (MIT and Apache-2.0, both in the repository root).
Source: "{#RepoRoot}\LICENSE*"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{userprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon
; For a PC whose graphics driver fails: the software renderer, slower but it starts.
Name: "{userprograms}\{#AppName} (safe graphics)"; Filename: "{app}\{#AppExe}"; Parameters: "--safe-graphics"; Comment: "Start with the software renderer if the normal start fails"

[Registry]
Root: HKCU; Subkey: "Software\Classes\.kopercad"; ValueType: string; ValueName: ""; ValueData: "KoperCAD.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\.novo"; ValueType: string; ValueName: ""; ValueData: "KoperCAD.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: associate
; Older projects keep the .novo extension and still open from Explorer.
Root: HKCU; Subkey: "Software\Classes\KoperCAD.Project"; ValueType: string; ValueName: ""; ValueData: "KoperCAD project"; Flags: uninsdeletekey; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\KoperCAD.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe},0"; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\KoperCAD.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: associate

; Only with the file-type task: an unticked task leaves .novo pointing at the old ProgID, so
; deleting it here would strip the icon and open-with from .novo files (INS B11).
Root: HKCU; Subkey: "Software\Classes\{#OldAppName}.Project"; Flags: dontcreatekey deletekey; Tasks: associate

; Clean up what the installer wrote under the earlier name (NovoElectric), so
; an upgrade leaves one shortcut and one file type behind.
[InstallDelete]
Type: files; Name: "{userprograms}\{#OldAppName}.lnk"
Type: files; Name: "{userdesktop}\{#OldAppName}.lnk"
Type: files; Name: "{app}\novoelectric.exe"

[UninstallDelete]
Type: files; Name: "{userprograms}\{#AppName} (safe graphics).lnk"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Code]
{ Closes the kopercad.exe that sits in the install folder, in ONE PowerShell call that bounds its own
  wait (Wait-Process -Timeout), so no loop of ours can run long and a hung step cannot block an
  install: ask the window to close, wait up to the given seconds for the answer to "Save changes?",
  then end what is left. A portable copy elsewhere is left alone. Per-user process, no admin rights.
  If company policy blocks PowerShell the step cannot run: the function returns False, and
  AskUserToCloseApp then checks whether the exe is really locked and asks for a manual close
  instead of leaving Inno's generic locked-file error (INS-030).
  The recovery copy is offered at the next start. }
function CloseRunningApp(Silent: Boolean): Boolean;
var
  Code, Seconds: Integer;
  Cmd, Path: String;
begin
  { KoperCAD asks "Save changes?" on close: an interactive install waits a minute for the answer,
    a silent one ten seconds. }
  if Silent then
    Seconds := 10
  else
    Seconds := 60;
  { A single quote in the path (a user called O'Brien) must be doubled inside a PowerShell '...' string. }
  Path := ExpandConstant('{app}\{#AppExe}');
  StringChangeEx(Path, '''', '''''', True);
  Cmd := '-NoProfile -NonInteractive -Command "$p = @(Get-Process kopercad -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -eq ''' + Path + ''' }); ' +
    'if ($p.Count -gt 0) { $p | ForEach-Object { [void]$_.CloseMainWindow() }; ' +
    '$p | Wait-Process -Timeout ' + IntToStr(Seconds) + ' -ErrorAction SilentlyContinue; ' +
    '$p | Where-Object { -not $_.HasExited } | Stop-Process -Force -ErrorAction SilentlyContinue }; exit 0"';
  Result := Exec('powershell.exe', Cmd, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

{ True when the installed file cannot be opened for writing with no one else holding it, which is
  what a running copy looks like to Windows. (A running exe can still be renamed, so a rename says
  nothing about it.) Nothing is written. }
function FileIsLocked(Name: String): Boolean;
var
  Path: String;
  Stream: TFileStream;
begin
  Path := ExpandConstant('{app}\') + Name;
  Result := False;
  if FileExists(Path) then
    try
      Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
      Stream.Free;
    except
      Result := True;
    end;
end;

{ KoperCAD or the command-line tool (kopercad-cli.exe, started from a terminal or a script) is
  running. The close step only matches the program, so the tool is found here. }
function AppIsLocked: Boolean;
begin
  Result := FileIsLocked('{#AppExe}') or FileIsLocked('kopercad-cli.exe');
end;

{ Windows can hold the exe a moment after its process has gone (seen in 1 of 90 updates on a hosted
  runner), so give it up to ten seconds before calling it locked. }
procedure WaitForRelease;
var
  Tries: Integer;
begin
  Tries := 0;
  while AppIsLocked and (Tries < 20) do
  begin
    Sleep(500);
    Tries := Tries + 1;
  end;
end;

{ Called after the automatic close step, always: that step can exit fine and still miss the
  process (an 8.3 short profile path, a program that ignores the close request, the command-line
  tool). While something still holds the files, say so in plain words and let the user close it,
  instead of Inno's generic locked-file message. Returns an empty string when the install may go on. }
function AskUserToCloseApp(CloseWorked, Silent: Boolean): String;
var
  Text, Why: String;
begin
  Result := '';
  WaitForRelease;
  if CloseWorked then
    Why := 'the installer could not close it'
  else
    Why := 'PowerShell is blocked by company policy, so the installer cannot close it';
  Text := 'KoperCAD (or its command-line tool, kopercad-cli) is still running: ' + Why + '.' + #13#10 + #13#10 +
    'Save your work and close KoperCAD yourself (File > Exit), and end kopercad-cli if you started it ' +
    'in a terminal, then choose Retry. Cancel stops without changing anything.' + #13#10 + #13#10 +
    'If neither is running, look whether kopercad.exe or kopercad-cli.exe in the program folder is ' +
    'set to read-only.';
  while AppIsLocked do
  begin
    if Silent then
    begin
      Result := 'KoperCAD or kopercad-cli is running and the installer could not close it (' + Why + '). Close it and run the installer again.';
      Exit;
    end;
    if MsgBox(Text, mbError, MB_RETRYCANCEL) = IDCANCEL then
    begin
      Result := 'Installation stopped: KoperCAD is still running. Close it and run the installer again.';
      Exit;
    end;
    { Retry pressed straight after closing: wait for the exe again. }
    WaitForRelease;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := AskUserToCloseApp(CloseRunningApp(WizardSilent), WizardSilent);
end;

function InitializeUninstall: Boolean;
var
  Problem: String;
begin
  { WizardSilent exists only in Setup; the uninstaller has UninstallSilent. }
  Problem := AskUserToCloseApp(CloseRunningApp(UninstallSilent), UninstallSilent);
  Result := Problem = '';
  if not Result and not UninstallSilent then
    MsgBox(Problem, mbInformation, MB_OK);
end;

{ The program is removed; projects are never touched. Settings, logs, caches and add-ons stay
  unless the user asks for them to go, so a later reinstall finds the same preferences.
  Never delete a folder here: the program's own tool removes the files it knows one by one and
  leaves every other file, so nothing the program did not make can be lost. A silent uninstall
  asks nothing and removes no data; an update never runs the uninstaller. }
function HasUserData: Boolean;
begin
  Result := DirExists(ExpandConstant('{localappdata}\KoperCAD')) or
    DirExists(ExpandConstant('{userappdata}\KoperCAD')) or
    DirExists(ExpandConstant('{userappdata}\{#OldAppName}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
  Ran: Boolean;
begin
  { usUninstall: the tool is still installed. }
  if (CurUninstallStep = usUninstall) and (not UninstallSilent) and HasUserData then
    if MsgBox('Also remove KoperCAD data from this PC?' + #13#10 + #13#10 +
              'Removed: your settings and key bindings, installed add-ons, the saved AI and TraceParts ' +
              'keys, supplier sign-ins, logs and caches.' + #13#10 + #13#10 +
              'Kept: your project files, recovery copies and unsaved projects, and what you made: ' +
              'your parts, macros, custom devices, report designs, controller profiles, crane ' +
              'configurations, lists, placing rules, pin templates, ETIM model, lesson progress, fonts, ' +
              'lessons and cogs. Also your signing keys, 3D models and drawings, the publishers, ' +
              'suppliers and cogs you trust, and every file KoperCAD did not make.' + #13#10 + #13#10 +
              'To delete what is kept, open %APPDATA%\KoperCAD and %LOCALAPPDATA%\KoperCAD.' + #13#10 + #13#10 +
              'The preselected button keeps everything for a later reinstall.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      Ran := Exec(ExpandConstant('{app}\kopercad-cli.exe'),
        ExpandConstant('remove-user-data --local "{localappdata}" --roaming "{userappdata}"'),
        '', SW_HIDE, ewWaitUntilTerminated, Code);
      if (not Ran) or (Code <> 0) then
        MsgBox('Some KoperCAD data could not be removed and is still on this PC. ' +
               'The program itself is being uninstalled.', mbInformation, MB_OK);
    end;
end;
