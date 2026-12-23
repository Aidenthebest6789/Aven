#define AppVersion "0.1.0"
[Setup]
AppId=AvenDesktop
AppName=Aven
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Aven
PrivilegesRequired=lowest
WizardStyle=modern
SetupIconFile=..\src-tauri\icons\icon.ico
OutputDir=output
OutputBaseFilename=Aven-Setup-v{#AppVersion}
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\aven.exe
[Files]
Source: "..\src-tauri\target\release\aven.exe"; DestDir: "{app}"; Flags: ignoreversion
[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked
[Icons]
Name: "{userprograms}\Aven"; Filename: "{app}\aven.exe"
Name: "{userdesktop}\Aven"; Filename: "{app}\aven.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\aven.exe"; Description: "Launch Aven"; Flags: nowait postinstall skipifsilent
