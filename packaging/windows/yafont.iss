; YA! Font for Windows: one installer for every 64-bit PC. It carries YA! Font built for x64
; (Intel and AMD) and for ARM64 (Snapdragon and other ARM PCs), sees which processor the PC has and
; installs only the one made for it. Compiled with Inno Setup 6.3 or later (the first that knows
; ARM64 PCs) by build-installer.ps1 or the GitHub build, which pass the version and the build
; (Cargo.toml and BUILD.txt, as YA! Font's About window shows them):
;   ISCC.exe /DAppVersion=1.0 /DAppBuild=A20261229-1 packaging\windows\yafont.iss
; Paths are relative to this file; both programs must be built first.

#ifndef AppVersion
  #define AppVersion "0.0"
#endif
#ifndef AppBuild
  #define AppBuild "A00000000-0"
#endif
#define Root "..\.."

[Setup]
; The same id as the earlier installers (one per processor), so this one updates them.
AppId={{6C1E2B7A-4D0F-4E5B-9F3A-FC0FC0FC0001}
AppName=YA! Font
AppVersion={#AppVersion} (Build {#AppBuild})
AppVerName=YA! Font {#AppVersion} (Build {#AppBuild})
AppPublisher=YA! Font
AppComments=Explora, previsualiza, imprime y activa fuentes
DefaultDirName={autopf}\YA! Font
DefaultGroupName=YA! Font
DisableProgramGroupPage=yes
; Only for this user (no administrator needed) or, if chosen, for everyone.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
; Windows 10 22H2 (2022) or newer and Windows 11, 64-bit, on x64 or ARM64; a 64-bit program on both.
MinVersion=10.0.19045
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
OutputDir={#Root}\target\dist
OutputBaseFilename=YA-Font-{#AppVersion}-{#AppBuild}-Windows-Setup
SetupIconFile={#Root}\assets\icons\yafont.ico
UninstallDisplayIcon={app}\YAFont.exe
UninstallDisplayName=YA! Font
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; YA! Font keeps running beside the clock: it is closed to update or uninstall it.
CloseApplications=yes
ChangesAssociations=yes

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "portuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Exactly one of the two programs is installed, as YAFont.exe.
Source: "{#Root}\target\x86_64-pc-windows-msvc\release\YAFont.exe"; DestDir: "{app}"; Check: InstallX64; Flags: ignoreversion
Source: "{#Root}\target\aarch64-pc-windows-msvc\release\YAFont.exe"; DestDir: "{app}"; Check: InstallArm64; Flags: ignoreversion
Source: "{#Root}\assets\icons\yafont.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\assets\icons\yafont-library.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\YA! Font"; Filename: "{app}\YAFont.exe"; Comment: "Explora, previsualiza, imprime y activa fuentes"
Name: "{autodesktop}\YA! Font"; Filename: "{app}\YAFont.exe"; Tasks: desktopicon

[Registry]
; YA! Font libraries (.yfl files, and the earlier .fcl) open with YA! Font and show its library
; icon (every size Explorer's views use, in yafont-library.ico). A .yfl is a file of its own, so
; Explorer shows it as a YA! Font document, not as a folder.
Root: HKA; Subkey: "Software\Classes\.yfl"; ValueType: string; ValueName: ""; ValueData: "YAFont.Library"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.yfl"; ValueType: string; ValueName: "Content Type"; ValueData: "application/x-yafont-library"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.yfl"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.fcl"; ValueType: string; ValueName: ""; ValueData: "YAFont.Library"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\YAFont.Library"; ValueType: string; ValueName: ""; ValueData: "YA! Font Library"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\YAFont.Library\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\yafont-library.ico"
Root: HKA; Subkey: "Software\Classes\YAFont.Library\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\YAFont.exe"" ""%1"""
; The "start with Windows" entry YA! Font may have added goes when it is uninstalled.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "YA! Font"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\YAFont.exe"; Description: "{cm:LaunchProgram,YA! Font}"; Flags: nowait postinstall skipifsilent

[Code]
// The PC's own processor decides: ARM64 PCs get the ARM64 build (they could run the x64 one only
// through emulation, more slowly); every other 64-bit PC gets the x64 build.
function InstallArm64: Boolean;
begin
  Result := Is64BitInstallMode and (ProcessorArchitecture = paArm64);
end;

function InstallX64: Boolean;
begin
  Result := Is64BitInstallMode and (ProcessorArchitecture <> paArm64);
end;
