; The Windows installer of Geneiced, built by the release workflow with
; Inno Setup 6.3 or later:
;
;   iscc /DAppVersion=0.1.0 /DProgramDir=<folder> /DOutputDir=<folder> installer\geneiced.iss
;
; The program folder holds geneiced.exe, LICENSE.txt and
; THIRD-PARTY-LICENSES.html. The installer asks whether to install for the
; current user only (no administrator rights) or for all the users of the
; computer. Uninstalling leaves the library (trees, settings, logs) in
; %APPDATA%\Geneiced.

#ifndef AppVersion
  #error Define the version: /DAppVersion=X.Y.Z
#endif
#ifndef ProgramDir
  #error Define the folder of the program: /DProgramDir=<folder>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
; Identifies Geneiced among the installed applications. Never change it:
; a new version would then be installed beside the previous one instead of
; replacing it.
AppId={{396DD6E7-F3DF-4EF0-9F6F-FD016BE3BCF7}
AppName=Geneiced
AppVersion={#AppVersion}
AppVerName=Geneiced {#AppVersion}
AppPublisher=LangArthur
AppPublisherURL=https://github.com/LangArthur/geneiced
AppSupportURL=https://github.com/LangArthur/geneiced/issues
AppUpdatesURL=https://github.com/LangArthur/geneiced/releases
AppCopyright=Copyright (c) 2026 LangArthur
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Geneiced
VersionInfoDescription=Geneiced installer

; {autopf} is %LOCALAPPDATA%\Programs for the current user, Program Files
; for all users.
DefaultDirName={autopf}\Geneiced
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

; A running Geneiced is closed before its files are replaced.
CloseApplications=yes
RestartApplications=no

; The language of Windows, English when it is neither English nor French.
ShowLanguageDialog=auto

SetupIconFile=..\crates\geneiced\assets\geneiced.ico
UninstallDisplayIcon={app}\geneiced.exe
UninstallDisplayName=Geneiced
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=geneiced-{#AppVersion}-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ProgramDir}\geneiced.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProgramDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProgramDir}\THIRD-PARTY-LICENSES.html"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Geneiced"; Filename: "{app}\geneiced.exe"
Name: "{autodesktop}\Geneiced"; Filename: "{app}\geneiced.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\geneiced.exe"; Description: "{cm:LaunchProgram,Geneiced}"; Flags: nowait postinstall skipifsilent
