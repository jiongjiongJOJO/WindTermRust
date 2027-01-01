; Inno Setup script. The release job supplies AppVersion, AppArch and
; PayloadDir with /D switches. Defaults make local packaging predictable.
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef AppArch
  #define AppArch "x64"
#endif
#ifndef PayloadDir
  #define PayloadDir "build"
#endif

[Setup]
AppId={{A4FBAE98-2A31-4C72-9D6E-FC68F7D0C4C2}
AppName=WindTermRust
AppVersion={#AppVersion}
AppPublisher=WindTermRust maintainers
AppPublisherURL=https://github.com/jiongjiongJOJO/WindTermRust
AppSupportURL=https://github.com/jiongjiongJOJO/WindTermRust/issues
DefaultDirName={localappdata}\Programs\WindTermRust
DefaultGroupName=WindTermRust
UninstallDisplayIcon={app}\windterm.exe
OutputBaseFilename=WindTermRust-{#AppVersion}-{#AppArch}-setup
OutputDir=dist
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
#if AppArch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
PrivilegesRequired=lowest
ChangesAssociations=no

[Files]
Source: "{#PayloadDir}\windterm.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme

[Icons]
Name: "{group}\WindTermRust"; Filename: "{app}\windterm.exe"; Parameters: "--window"
Name: "{autodesktop}\WindTermRust"; Filename: "{app}\windterm.exe"; Parameters: "--window"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"

[Run]
Filename: "{app}\windterm.exe"; Parameters: "--window"; Description: "Launch WindTermRust"; Flags: nowait postinstall skipifsilent

