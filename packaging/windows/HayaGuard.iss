; Haya Guard setup (Inno Setup 6.5+). Build it with scripts\make-windows-setup.ps1.
;
; Setup only copies files and calls haya-guard-service.exe: that program puts the protection in place, writes down what
; was there before, and puts it all back on uninstall. If anything fails, setup says so and stops.
;
; An update keeps the old programs, and goes back to them when the new ones can't be copied or don't run. The service
; starts this same setup with /VERYSILENT for that: see docs\AUTO-UPDATE.md.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Bin
  #define Bin "..\..\build\bin"
#endif
#ifdef Rehearsal
  #define AppName "Haya Guard Rehearsal"
#else
  #define AppName "Haya Guard"
#endif
#define AppExe "haya-guard.exe"
#define ServiceExe "haya-guard-service.exe"

[Setup]
; Fixed for good: Windows knows the installed app by this id
#ifdef Rehearsal
  #define UninstallId "HayaGuardRehearsal"
AppId=HayaGuardRehearsal
SetupMutex=HayaGuardRehearsal.Setup
#else
  #define UninstallId "{5B0B8E0C-6A57-4E57-9C53-0B5B4E3A7D21}"
AppId={{5B0B8E0C-6A57-4E57-9C53-0B5B4E3A7D21}
; One setup at a time. The service looks for it too (engine\src\win\updates.rs)
SetupMutex=HayaGuard.Setup,Global\HayaGuard.Setup
#endif
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
VersionInfoVersion={#AppVersion}
#if defined(TestBuild) || defined(Rehearsal)
; scripts\release.ps1 refuses a setup that says this
VersionInfoDescription=TEST BUILD, not for use
#endif
DefaultDirName={autopf}\{#AppName}
; Nothing to choose: no folder, group or option pages
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
#ifdef Rehearsal
; For trying this script with stand-in programs, without administrator rights: see tests\setup-rehearsal.ps1
PrivilegesRequired=lowest
#else
PrivilegesRequired=admin
#endif
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
WizardStyle=modern dynamic
SetupIconFile=..\..\app\assets\haya-guard.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
; The programs in use are stopped below, in the right order
CloseApplications=no
RestartApplications=no
OutputDir=..\..\build
OutputBaseFilename=Haya-Guard-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes

[Messages]
WelcomeLabel1=Welcome to {#AppName}
WelcomeLabel2=This sets up protection from adult content on this PC. It takes about a minute, and there is nothing to choose.
FinishedHeadingLabel=You’re protected
FinishedLabelNoIcons={#AppName} is running.
FinishedLabel={#AppName} is running. Open it from the Start menu at any time.

[Files]
Source: "{#Bin}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\haya-guard-watcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\page\blocked.html"; DestDir: "{app}\page"; Flags: ignoreversion
Source: "..\..\app\assets\AmiriQuran-Regular.ttf"; DestDir: "{app}\page"; Flags: ignoreversion
Source: "{#Bin}\NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\app\assets\AmiriQuran-OFL.txt"; DestDir: "{app}"; Flags: ignoreversion
; Last: Windows starts whatever service is there after a power cut, so it stays the old one for as long as possible
Source: "{#Bin}\{#ServiceExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; A silent update leaves it alone: it would bring back one that was deleted, and remove it if the update failed.
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; Check: MakesShortcut

[Run]
; As the person who started setup, not as administrator
Filename: "{app}\{#AppExe}"; Description: "Open {#AppName}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallDelete]
; Written by the service after setup
Type: files; Name: "{app}\page\data.js"
; Left by an update that couldn't put everything back
Type: filesandordirs; Name: "{app}\previous"
Type: filesandordirs; Name: "{app}\previous.part"
Type: files; Name: "{app}\*.failed"
Type: files; Name: "{app}\page\*.failed"

[Code]
const
  // What --ensure ends with while an update runs (engine\src\win\install.rs)
  UpdateRuns = 3;
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#UninstallId}_is1';

var
  // Each is true only for what this setup itself did: one that stops early must not touch another one's work.
  Stopped, Kept, Installed, WentBack: Boolean;
  OldName, OldVersion: String;

function MakesShortcut(): Boolean;
begin
  Result := not (WizardSilent() and (OldVersion <> ''));
end;

function Service(const Command: String): Integer;
begin
  if not Exec(ExpandConstant('{app}\{#ServiceExe}'), Command, '', SW_HIDE, ewWaitUntilTerminated, Result) then
    Result := -1;
end;

// Something of the app is in place on this PC. After a first install that failed, everything was put back already: then
// starting the service would only change the PC again.
function InPlace: Boolean;
begin
#ifdef Rehearsal
  Result := not FileExists(ExpandConstant('{app}\..\rolled-back'));
#else
  Result := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\HayaGuard') or DirExists(ExpandConstant('{commonappdata}\HayaGuard'));
#endif
end;

// Runs one of Windows' own tools. A rehearsal only writes down what it would have done.
procedure Tool(const Name, Arguments: String);
var
  Code: Integer;
begin
#ifdef Rehearsal
  if not IsUninstaller then
    Exec(ExpandConstant('{src}\windows.exe'), Name + ' ' + Arguments, '', SW_HIDE, ewWaitUntilTerminated, Code);
#else
  Exec(ExpandConstant('{sys}\') + Name, Arguments, '', SW_HIDE, ewWaitUntilTerminated, Code);
#endif
end;

procedure CloseWindow;
begin
  Tool('taskkill.exe', '/F /IM {#AppExe}');
end;

// Settings, readable only for administrators
function DataFile(const Name: String): String;
begin
#ifdef Rehearsal
  Result := ExpandConstant('{app}\..\data\') + Name;
#else
  Result := ExpandConstant('{commonappdata}\HayaGuard\') + Name;
#endif
end;

// Says that an update runs. The service's program believes it for 10 minutes from now, so it can't stay by mistake.
procedure MarkUpdate;
begin
  SaveStringToFile(DataFile('updating'), '', False);
end;

// Every file that the versions could disagree about. The service first: [Files] replaces it last, so whenever it is the old
// one, the rest has to be too. After a power cut that is how --ensure knows what to do (settle in install.rs).
function ProgramFile(const I: Integer): String;
begin
  case I of
    0: Result := '{#ServiceExe}';
    1: Result := '{#AppExe}';
    2: Result := 'haya-guard-watcher.exe';
  else
    Result := 'page\blocked.html';
  end;
end;

function CreateFile(Name: String; Access, Share, Security, Creation, Flags, Template: LongWord): THandle;
external 'CreateFileW@kernel32.dll stdcall setuponly';
function FlushFileBuffers(Handle: THandle): LongBool;
external 'FlushFileBuffers@kernel32.dll stdcall setuponly';
function CloseHandle(Handle: THandle): LongBool;
external 'CloseHandle@kernel32.dll stdcall setuponly';
function MoveFileEx(From, Dest: String; Flags: LongWord): LongBool;
external 'MoveFileExW@kernel32.dll stdcall setuponly';

// A copy that is really on the disk, so that a power cut can't leave it empty. If only that last part fails, it still counts.
function Keep(const From, Dest: String): Boolean;
var
  Handle: THandle;
begin
  Result := CopyFile(From, Dest, False);
  if not Result then
    Exit;
  Handle := CreateFile(Dest, $40000000 {write}, 3 {others may read and write}, 0, 3 {existing}, 0, 0);
  FlushFileBuffers(Handle);
  CloseHandle(Handle);
end;

procedure ForgetOld;
var
  I: Integer;
begin
  DelTree(ExpandConstant('{app}\previous'), True, True, True);
  DelTree(ExpandConstant('{app}\previous.part'), True, True, True);
  for I := 0 to 3 do
    if FileExists(ExpandConstant('{app}\') + ProgramFile(I)) then
      DeleteFile(ExpandConstant('{app}\') + ProgramFile(I) + '.failed');
  Kept := False;
end;

// Once the old service has stopped. False: something couldn't be kept, so nothing may be replaced.
function KeepOld: Boolean;
var
  I: Integer;
  Old: String;
begin
  RegQueryStringValue(HKA, UninstallKey, 'DisplayName', OldName);
  RegQueryStringValue(HKA, UninstallKey, 'DisplayVersion', OldVersion);
  // Left by an update that couldn't go back: not the version that is being replaced now
  ForgetOld;
  DeleteFile(DataFile('config.previous.json'));
  // Under another name until all of it is there
  Result := ForceDirectories(ExpandConstant('{app}\previous.part\page'));
  for I := 0 to 3 do
  begin
    Old := ExpandConstant('{app}\') + ProgramFile(I);
    // One that is missing is a broken copy that this setup repairs
    if FileExists(Old) then
      Result := Keep(Old, ExpandConstant('{app}\previous.part\') + ProgramFile(I)) and Result;
  end;
  // Not beside the programs, where everyone may read
  if FileExists(DataFile('config.json')) then
    Result := Keep(DataFile('config.json'), DataFile('config.previous.json')) and Result;
  Result := Result and RenameFile(ExpandConstant('{app}\previous.part'), ExpandConstant('{app}\previous'));
  Kept := Result;
  if not Result then
  begin
    ForgetOld;
    DeleteFile(DataFile('config.previous.json'));
  end;
end;

procedure EndPrograms;
begin
  Tool('taskkill.exe', '/F /IM {#ServiceExe}');
  Tool('taskkill.exe', '/F /IM haya-guard-watcher.exe');
  CloseWindow;
  Sleep(1000);
end;

function SameFile(const A, B: String): Boolean;
begin
  try
    Result := GetSHA256OfFile(A) = GetSHA256OfFile(B);
  except
    Result := False;
  end;
end;

function RenameBack(const I: Integer): Boolean;
var
  Now, Old: String;
begin
  Now := ExpandConstant('{app}\') + ProgramFile(I);
  Old := ExpandConstant('{app}\previous\') + ProgramFile(I);
  Result := not FileExists(Old);
  if Result then
    Exit;
  if FileExists(Now) then
  begin
    DeleteFile(Now + '.failed');
    // It never changed. Someone who holds it open must not keep the others from going back
    Result := SameFile(Now, Old);
    if Result then
      Exit;
    if not RenameFile(Now, Now + '.failed') then
      Exit;
  end;
  Result := RenameFile(Old, Now);
  if not Result then
    RenameFile(Now + '.failed', Now);
end;

procedure UndoRenameBack(const I: Integer);
var
  Now: String;
begin
  Now := ExpandConstant('{app}\') + ProgramFile(I);
  if FileExists(Now + '.failed') and RenameFile(Now, ExpandConstant('{app}\previous\') + ProgramFile(I)) then
    RenameFile(Now + '.failed', Now);
end;

// Puts all of the old files back, or none: the programs of two versions may not understand each other. It renames, which
// works while a program is still ending, needs no space on the disk and never leaves half a file.
function PutBack: Boolean;
var
  I, J, Attempt: Integer;
begin
  Result := False;
  for Attempt := 1 to 10 do
  begin
    I := 0;
    while (I <= 3) and RenameBack(I) do
      I := I + 1;
    Result := I > 3;
    if Result then
      Break;
    for J := I - 1 downto 0 do
      UndoRenameBack(J);
    EndPrograms;
  end;
  // They can be deleted only once the new programs have ended. Until then the old service must not start.
  for I := 0 to 3 do
    for J := 1 to 50 do
    begin
      if not FileExists(ExpandConstant('{app}\') + ProgramFile(I) + '.failed') or DeleteFile(ExpandConstant('{app}\') + ProgramFile(I) + '.failed') then
        Break;
      Sleep(100);
    end;
end;

// The new version can't be copied or doesn't run. Nothing here may depend on its programs.
procedure GoBack;
var
  Back: Boolean;
  Attempt: Integer;
begin
  MarkUpdate;
  // Otherwise Windows starts a service that crashes again after a second
  Tool('sc.exe', 'failure HayaGuard reset= 0 actions= ""');
  EndPrograms;
  // Otherwise the new files are all there is, and Windows' record says so too. The old ones stay kept.
  Back := PutBack;
  if Back then
  begin
    // Renamed over the other one, so there is always a whole file (1: replace it, 8: only return when it is on the disk).
    // If something holds that one open for seconds, both stay, and the service decides.
    for Attempt := 1 to 50 do
    begin
      if not FileExists(DataFile('config.previous.json')) then
        Break;
      if MoveFileEx(DataFile('config.previous.json'), DataFile('config.json'), 1 or 8) then
        Break;
      Sleep(100);
    end;
    if OldVersion <> '' then
    begin
      RegWriteStringValue(HKA, UninstallKey, 'DisplayName', OldName);
      RegWriteStringValue(HKA, UninstallKey, 'DisplayVersion', OldVersion);
    end;
    ForgetOld;
  end;
  Kept := False;
  // Also when the old files couldn't be put back: whatever is there protects better than nothing. This restores the
  // automatic restarts too. If it fails, DeinitializeSetup tries again, also to put the files back.
  if Service('--ensure --by-setup') = 0 then
  begin
    WentBack := Back;
    Stopped := False;
  end
  else
    Kept := not Back;
  DeleteFile(DataFile('updating'));
end;

// Nothing was replaced: start the old service again now, because the message that follows can wait for hours
procedure StartAgain;
begin
  if not InPlace then
    Exit;
  if Service('--ensure --by-setup') = 0 then
    Stopped := False;
  DeleteFile(DataFile('updating'));
end;

// An update: stop the running copy first. The settings on the PC stay in place meanwhile, so it stays protected.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Later: Boolean;
  Code: Integer;
begin
  Result := '';
  if not FileExists(ExpandConstant('{app}\{#ServiceExe}')) then
    Exit;
  // Unpacked before the service stops, so that nothing is waited for afterwards
  Later := InPlace;
  if Later then
    try
      ExtractTemporaryFile('{#ServiceExe}');
    except
      Later := False;
    end;
  CloseWindow;
  Stopped := True;
  MarkUpdate;
  if Service('--stop-for-update') <> 0 then
    Result := '{#AppName} is busy. Restart this PC, then run this setup again. You are still protected.'
  else
  begin
    // Up to 0.1.3 the old program has just deleted the repair task. This makes the postponed one, for {app} and not for
    // this copy. Nothing has to undo it: it is what the task always is, only later.
    if Later then
      Exec(ExpandConstant('{tmp}\{#ServiceExe}'), '--repair-later "' + ExpandConstant('{app}') + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
    if not KeepOld then
      Result := 'There may be too little free space on this PC. Make some room, then run this setup again. You are still protected.';
  end;
  if Result <> '' then
    StartAgain
  else
    // Someone may have opened it again meanwhile
    CloseWindow;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    Exit;
  WizardForm.StatusLabel.Caption := 'Turning protection on…';
  WizardForm.FilenameLabel.Caption := '';
  Installed := Service('--install') = 0;
  if Installed and Stopped then
  begin
    ForgetOld;
    DeleteFile(DataFile('config.previous.json'));
    DeleteFile(DataFile('updating'));
  end;
  // After a first install that failed, the service has put everything back already, and there is nothing to go back to
  if not Installed and Kept and InPlace then
    GoBack;
  if WentBack then
    SuppressibleMsgBox('The new version doesn’t work on this PC, so the one you had is back. You are still protected.',
      mbInformation, MB_OK, IDOK)
  else if not Installed then
    SuppressibleMsgBox('Protection could not be turned on completely. Check that this PC is online, then run this setup again.',
      mbError, MB_OK, IDOK);
end;

// Says what is true on the last page when turning protection on failed
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and not Installed then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'Not finished yet';
    if WentBack then
      WizardForm.FinishedLabel.Caption := 'The version you had is back, and you are still protected.'
    else
      WizardForm.FinishedLabel.Caption := 'Protection is not completely on. Check that this PC is online, then run this setup again.';
  end;
end;

// Stopped for an update that then didn't happen, or only in part: go back, or start it again
procedure DeinitializeSetup;
begin
  if not Stopped then
    Exit;
  if not Installed and InPlace then
  begin
    if Kept then
    begin
      GoBack;
      Kept := False;
    end;
    if Stopped then
      Service('--ensure --by-setup');
  end;
  if Kept then
    ForgetOld;
  DeleteFile(DataFile('updating'));
end;

// The app's own question and wait come first, and nothing is removed unless they end in "Remove now".
// Windows' extra "are you sure?" would only come after that, so the uninstaller starts itself again without it.
function InitializeUninstall: Boolean;
var
  Code: Integer;
begin
  Result := False;
  if not UninstallSilent then
  begin
    Exec(ExpandConstant('{uninstallexe}'), '/SILENT', '', SW_SHOWNORMAL, ewNoWait, Code);
    Exit;
  end;
  if not InPlace then
  begin
    CloseWindow;
    Result := True;
    Exit;
  end;
  // A service that was damaged gets a chance to start, so that it can keep the wait and approve
  if Service('--ensure') = UpdateRuns then
  begin
    SuppressibleMsgBox('{#AppName} is being updated. Try again in 10 minutes.', mbInformation, MB_OK, IDOK);
    Exit;
  end;
  if not Exec(ExpandConstant('{app}\{#AppExe}'), '--uninstall', '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
    Code := 1;
  if Code <> 0 then
    Exit;
  CloseWindow;
  Result := Service('--remove') = 0;
  if not Result then
    SuppressibleMsgBox('This PC could not be put back completely, so {#AppName} stays installed for now. Restart this PC, then uninstall again.',
      mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usDone then
    SuppressibleMsgBox('{#AppName} is removed. This PC is back as it was before.', mbInformation, MB_OK, IDOK);
end;
