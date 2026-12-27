#ifndef AppVersion
  #error Pass the release version with /DAppVersion=<version>
#endif
#ifndef NumericVersion
  #define NumericVersion AppVersion
#endif

[Setup]
AppId={{082FE823-CEBE-4C60-995A-18461CFE6069}
AppName=Loom
AppVersion={#AppVersion}
AppVerName=Loom {#AppVersion}
AppPublisher=raloonsoc
AppPublisherURL=https://github.com/raloonsoc/loom
AppSupportURL=https://github.com/raloonsoc/loom/issues
AppUpdatesURL=https://github.com/raloonsoc/loom/releases
VersionInfoVersion={#NumericVersion}
DefaultDirName={autopf}\Loom
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\assets\brand\loom.ico
UninstallDisplayIcon={app}\loom.exe
UninstallDisplayName=Loom
OutputDir=..\..
OutputBaseFilename=Loom-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\loom.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Loom"; Filename: "{app}\loom.exe"
Name: "{autodesktop}\Loom"; Filename: "{app}\loom.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\loom.exe"; Description: "{cm:LaunchProgram,Loom}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\loom.exe"; Flags: nowait; Check: RelaunchRequested

[Code]
function RelaunchRequested: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|no}') = 'yes';
end;
