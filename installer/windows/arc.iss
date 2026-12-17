#ifndef Version
  #define Version "0.0.0"
#endif
#define Root "..\.."

[Setup]
AppId={{6E0D3B0B-5B0E-4C39-9C43-7B4B7B2D6A11}
AppName=Arc
AppVersion={#Version}
AppVerName=Arc {#Version}
AppPublisher=Muhammad Owais Warsi
AppPublisherURL=https://muhammad-owais-warsi.github.io/arc/
DefaultDirName={localappdata}\Programs\Arc
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile={#Root}\LICENSE
SetupIconFile={#Root}\assets\logo\arc.ico
UninstallDisplayIcon={app}\arc.exe
UninstallDisplayName=Arc
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir={#Root}\dist
OutputBaseFilename=Arc-{#Version}-windows-x64-setup

[Tasks]
Name: desktopicon; Description: "Add Arc to the desktop"; Flags: unchecked

[Files]
Source: "{#Root}\target\release\arc.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\CREDITS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\dist\LIBRARY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Arc"; Filename: "{app}\arc.exe"
Name: "{autodesktop}\Arc"; Filename: "{app}\arc.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\arc.exe"; Description: "Open Arc"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\arc.exe.old"
