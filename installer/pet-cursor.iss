; Pet Cursor for Windows - Inno Setup 6 Script
#define MyAppName "Pet Cursor"
#define MyAppVersion "0.3.3"
#define MyAppPublisher "awu5425"
#define MyAppURL "https://github.com/awu5425/pet-cursor-win"
#define MyAppExeName "pet-cursor.exe"

[Setup]
AppId={{B7E4F3D2-6C19-4E8A-9B35-1D7A8C2E4F10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\PetCursor
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=PetCursor-Setup-v{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#MyAppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut (Pet Cursor)"; GroupDescription: "Additional shortcuts:"
Name: "startupicon"; Description: "Start Pet Cursor automatically when Windows signs in"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Pet Cursor (雪纳瑞)"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--pet schnauzer"
Name: "{group}\恢复原始鼠标 (Restore Cursor)"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--restore"
Name: "{group}\卸载 {#MyAppName} (Uninstall)"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--pet schnauzer"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "PetCursor"; ValueData: """{app}\{#MyAppExeName}"" --pet schnauzer"; Flags: uninsdeletevalue; Tasks: startupicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--pet schnauzer"; Description: "Launch {#MyAppName} (Schnauzer)"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopAndRestoreCursor();
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM cat-cursor.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  if FileExists(ExpandConstant('{app}\{#MyAppExeName}')) then
    Exec(ExpandConstant('{app}\{#MyAppExeName}'), '--restore', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopAndRestoreCursor();
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopAndRestoreCursor();
end;