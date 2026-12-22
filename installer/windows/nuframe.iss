#ifndef AppVersion
  #define AppVersion "0.0.2"
#endif

[Setup]
AppId={{B7D2F5E1-8C12-4F8B-9B0D-7D6A52F9A001}
AppName=Nuframe - CBR/CBZ Comic Optimizer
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
