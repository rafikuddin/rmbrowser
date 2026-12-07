; RM Browser installer (Inno Setup 6.3 or newer).
;
; Installs for the current user only (no administrator prompt) into %LOCALAPPDATA%\Programs\RM Browser,
; adds a Start menu entry, and shows up in Settings > Apps > Installed apps, so it is a normal
; installed app and not a portable one. The same file is also what the browser runs, silently,
; to update itself.
;
; Build:  ISCC /DMyVersion=0.1.0 /DMyBuild=42 packaging\windows\rm-browser.iss
; Needs target\release\rm-browser.exe to exist. Writes dist\RM-Browser-Setup.exe.
; Paths below are relative to this file.

#ifndef MyVersion
  #define MyVersion "0.0.0"
#endif
#ifndef MyBuild
  #define MyBuild "0"
#endif

#define MyName "RM Browser"
#define MyExe "rm-browser.exe"

[Setup]
; Never change this id: it is how a new installer finds the old install and updates it in place.
AppId={{6F0C2B7E-3D41-4C8A-9B52-0B0A5E1D0A01}
AppName={#MyName}
AppVersion={#MyVersion}
AppVerName={#MyName} {#MyVersion}
AppPublisher=RM Browser
VersionInfoVersion={#MyVersion}.{#MyBuild}
VersionInfoProductName={#MyName}
DefaultDirName={autopf}\{#MyName}
DefaultGroupName={#MyName}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=RM-Browser-Setup
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyExe}
UninstallDisplayName={#MyName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Close the running browser before replacing it. The browser is started again by [Run] below.
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "..\..\target\release\{#MyExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyName}"; Filename: "{app}\{#MyExe}"
Name: "{autodesktop}\{#MyName}"; Filename: "{app}\{#MyExe}"; Tasks: desktopicon

[Run]
; After a normal install: offer to start it.
Filename: "{app}\{#MyExe}"; Description: "Start {#MyName}"; Flags: nowait postinstall skipifsilent
; After a silent install (this is how updates run): start it again, the open tabs come back.
Filename: "{app}\{#MyExe}"; Flags: nowait skipifnotsilent

; Settings, bookmarks and the sign-in are kept in the user's data folder. Uninstalling leaves them there on
; purpose, so installing again (or restoring the cloud backup) brings everything back.
