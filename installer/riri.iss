; riri's installer (Inno Setup 6). The workflow (.github/workflows/build.yml) builds it; by hand:
;   cargo build --release --workspace
;   iscc /DMyVersion=0.1.0 /DMyNumber=0.1.0 installer\riri.iss
; The result: target\installer\riri-setup-<version>.exe

#ifndef MyVersion
  #define MyVersion "0.1.0"
#endif
#ifndef MyNumber
  #define MyNumber "0.1.0"
#endif
#define Bin "..\target\release"
; closes the bar the way taskkill without /f does, so it puts the Windows taskbar back, and waits until it is gone.
; Only used in [Code]: the "; " inside would end a value in the sections above.
#define StopBar "-NoProfile -Command ""taskkill /im topbar.exe 2>$null; Wait-Process -Name topbar -Timeout 10 -ErrorAction SilentlyContinue"""

[Setup]
AppId={{7B1E3C52-6A8F-4C1D-9E2B-5F0A7D3C9B41}
AppName=riri
AppVersion={#MyVersion}
VersionInfoVersion={#MyNumber}
AppPublisher=Araryarch67
AppPublisherURL=https://github.com/Araryarch67/riri
AppSupportURL=https://github.com/Araryarch67/riri/issues
DefaultDirName={autopf}\riri
DefaultGroupName=riri
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 1809 or newer
MinVersion=10.0.17763
OutputDir=..\target\installer
OutputBaseFilename=riri-setup-{#MyVersion}
SetupIconFile=..\topbar\app.ico
UninstallDisplayIcon={app}\topbar.exe
UninstallDisplayName=riri
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE-MIT
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Start riri when I sign in (it replaces the Windows taskbar while it runs)"

[Files]
Source: "{#Bin}\topbar.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\rust-explorer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\rtaskmgr-win32.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\rust-settings.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\rs-du.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\riri"; Filename: "{app}\topbar.exe"
Name: "{group}\Files (riri)"; Filename: "{app}\rust-explorer.exe"
Name: "{group}\Task Manager (riri)"; Filename: "{app}\rtaskmgr-win32.exe"
Name: "{group}\Settings (riri)"; Filename: "{app}\rust-settings.exe"
Name: "{group}\Uninstall riri"; Filename: "{uninstallexe}"

[Run]
; at sign-in, elevated like WinRust's bar: its keyboard hook and window moves then also reach admin windows
Filename: "schtasks.exe"; Parameters: "/create /tn ""riri"" /tr ""\""{app}\topbar.exe\"""" /sc onlogon /rl highest /f"; Flags: runhidden; Tasks: startup
Filename: "{app}\topbar.exe"; Description: "Start riri now"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "schtasks.exe"; Parameters: "/delete /tn ""riri"" /f"; Flags: runhidden; RunOnceId: "DeleteTask"

[Code]
// an update replaces topbar.exe: close the running bar first, cleanly, so the taskbar is not left hidden
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec('powershell.exe', '{#StopBar}', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

// before the uninstaller removes the files: the same clean close, so the Windows taskbar comes back
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep = usUninstall then
    Exec('powershell.exe', '{#StopBar}', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;
