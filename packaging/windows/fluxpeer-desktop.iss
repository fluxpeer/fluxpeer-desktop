; Fluxpeer Desktop Windows Installer (Inno Setup 6)
; Bundles both fluxpeer-desktop.exe (GUI) and fluxpeer.exe (daemon/CLI).

#ifndef MyAppVersion
  #define MyAppVersion "0.9.0-beta.2"
#endif
#ifndef StageDir
  #define StageDir "."
#endif
#ifndef OutputName
  #define OutputName "fluxpeer-desktop-setup"
#endif

[Setup]
AppId={{7F6A3B9E-5E2C-4C1B-9A40-8D6C3F21E8B1}
AppName=Fluxpeer
AppVersion={#MyAppVersion}
AppPublisher=Fluxpeer (Sylvode)
AppPublisherURL=https://fluxpeer.org
AppSupportURL=https://github.com/fluxpeer/fluxpeer-desktop/issues
DefaultDirName={autopf}\Fluxpeer
DefaultGroupName=Fluxpeer
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
OutputDir=.
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\fluxpeer-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\fluxpeer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Fluxpeer"; Filename: "{app}\fluxpeer-desktop.exe"
Name: "{autodesktop}\Fluxpeer"; Filename: "{app}\fluxpeer-desktop.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\fluxpeer-desktop.exe"; Description: "{cm:LaunchProgram,Fluxpeer}"; Flags: nowait postinstall skipifsilent
