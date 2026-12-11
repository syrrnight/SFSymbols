; One installer for x64 and ARM64. Installs per user, so no administrator prompt.
#ifndef Version
  #define Version "1.0.0"
#endif
#define Build "1"

[Setup]
AppId={{6F1C2B7E-3A4D-4E8B-9C21-5D7A9E0B4F63}
AppName=SFSymbols
AppVersion={#Version}
AppVerName=SFSymbols {#Version}
VersionInfoVersion={#Version}.{#Build}
DefaultDirName={autopf}\SFSymbols
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible arm64
ArchitecturesInstallIn64BitMode=x64compatible arm64
SetupIconFile=..\crates\night-catalog\assets\app-icon.ico
UninstallDisplayIcon={app}\SFSymbols.exe
OutputDir=..\dist
OutputBaseFilename=SFSymbols-{#Version}-Windows-Universal
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\sfsymbols.exe"; DestDir: "{app}"; DestName: "SFSymbols.exe"; Check: not IsArm64; Flags: ignoreversion
Source: "..\target\aarch64-pc-windows-msvc\release\sfsymbols.exe"; DestDir: "{app}"; DestName: "SFSymbols.exe"; Check: IsArm64; Flags: ignoreversion

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Icons]
Name: "{autoprograms}\SFSymbols"; Filename: "{app}\SFSymbols.exe"
Name: "{autodesktop}\SFSymbols"; Filename: "{app}\SFSymbols.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\SFSymbols.exe"; Description: "{cm:LaunchProgram,SFSymbols}"; Flags: nowait postinstall skipifsilent
