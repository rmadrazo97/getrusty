; Inno Setup script for the Rusty Shot Windows installer (Inno Setup 6.3 or later).
; scripts/package.sh compiles it with:
;   iscc /DAppVersion=<version> /DStageDir=<dir> /DOutputDir=<dir> /DOutputName=<name> installer.iss
; StageDir holds rusty-shot.exe, rusty-shot.ico, LICENSE and README.md.
;
; Per-user install: no admin prompt, files under %LOCALAPPDATA%\Programs\Rusty Shot, a Start
; menu shortcut with the app icon, an uninstaller in Settings > Apps, and a "Launch Rusty Shot"
; checkbox on the last page.

#ifndef AppVersion
  #error AppVersion is not defined
#endif
#ifndef StageDir
  #error StageDir is not defined
#endif
#ifndef OutputDir
  #error OutputDir is not defined
#endif
#ifndef OutputName
  #error OutputName is not defined
#endif

#define AppName "Rusty Shot"
#define AppExe "rusty-shot.exe"
#define AppIco "rusty-shot.ico"

[Setup]
; Keep AppId stable across versions so an upgrade replaces the installed copy.
AppId=app.getrusty.rusty-shot
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Rusty
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SourceDir={#StageDir}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
SetupIconFile={#StageDir}\{#AppIco}
UninstallDisplayIcon={app}\{#AppIco}
UninstallDisplayName={#AppName}
CloseApplications=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppIco}"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppIco}"

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent
