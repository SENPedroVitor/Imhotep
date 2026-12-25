#define Version GetEnv("IMHOTEP_VERSION")
[Setup]
AppId=ImhotepStudio
AppName=Imhotep Studio
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Imhotep
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
OutputDir=..
OutputBaseFilename=imhotep-windows-setup
Compression=lzma2/fast
SolidCompression=yes
UninstallDisplayIcon={app}\Imhotep.exe
[Files]
Source: "..\dist\imhotep-windows-x64\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{userprograms}\Imhotep"; Filename: "{app}\Imhotep.exe"
[Registry]
Root: HKCU; Subkey: "Software\Classes\.imhotep\OpenWithProgids"; ValueType: string; ValueName: "Imhotep.Project"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Imhotep.Project"; ValueType: string; ValueData: "Projeto Imhotep"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Imhotep.Project\DefaultIcon"; ValueType: string; ValueData: "{app}\Imhotep.exe,0"
Root: HKCU; Subkey: "Software\Classes\Imhotep.Project\shell\open\command"; ValueType: string; ValueData: """{app}\Imhotep.exe"" --open ""%1"""
