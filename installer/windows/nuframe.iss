#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif

[Setup]
AppId={{B7D2F5E1-8C12-4F8B-9B0D-7D6A52F9A001}
AppName=Nuframe - Comic Optimizer
AppVersion={#AppVersion}
AppPublisher=RustedNewfie
AppPublisherURL=https://RustedNewfie.github.io
DefaultDirName={autopf}\Nuframe
DefaultGroupName=Nuframe
OutputDir=..\..\dist
OutputBaseFilename=Nuframe-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\icon.ico
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Files]
Source: "..\..\target\release\nuframe-comic-optimizer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Nuframe"; Filename: "{app}\nuframe-comic-optimizer.exe"
Name: "{autodesktop}\Nuframe"; Filename: "{app}\nuframe-comic-optimizer.exe"

[Tasks]
Name: "fileassoc"; Description: "Register Nuframe in the ""Open With"" menu for comic archives (CBZ/CBR/CB7/CBT)"

[Registry]
; Single ProgID for all comic archive formats. Only OpenWithProgids +
; Capabilities are registered; extension defaults are never touched, so the
; user's default comic app is not stolen. HKA follows the install mode
; (per-user vs per-machine).
Root: HKA; Subkey: "Software\Classes\Nuframe.ComicArchive"; ValueType: string; ValueName: ""; ValueData: "Comic book archive"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Nuframe.ComicArchive\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\nuframe-comic-optimizer.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Nuframe.ComicArchive\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\nuframe-comic-optimizer.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.cbz\OpenWithProgids"; ValueType: string; ValueName: "Nuframe.ComicArchive"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.cbr\OpenWithProgids"; ValueType: string; ValueName: "Nuframe.ComicArchive"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.cb7\OpenWithProgids"; ValueType: string; ValueName: "Nuframe.ComicArchive"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.cbt\OpenWithProgids"; ValueType: string; ValueName: "Nuframe.ComicArchive"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Nuframe - Comic Optimizer"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Batch-optimize CBZ/CBR/CB7/CBT comic book archives"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cbz"; ValueData: "Nuframe.ComicArchive"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cbr"; ValueData: "Nuframe.ComicArchive"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cb7"; ValueData: "Nuframe.ComicArchive"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Nuframe\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cbt"; ValueData: "Nuframe.ComicArchive"; Tasks: fileassoc
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Nuframe"; ValueData: "Software\Nuframe\Capabilities"; Flags: uninsdeletevalue; Tasks: fileassoc
