; The Windows installer of vhs-phys. scripts/windows_installer.sh builds it with Inno Setup from the
; folder scripts/package.sh makes:
;
;   ISCC /DAppVersion=0.1.0 /DPackageDir=<package folder> /DOutputDir=<folder> /DOutputBaseFilename=<name> vhs-phys.iss
;
; ffmpeg is not in the installer. Setup downloads a pinned gyan.dev build (a GPL build, which has the
; libx264 encoder vhsphys writes with), checks its SHA-256, and puts ffmpeg.exe and ffprobe.exe beside
; vhs-phys.exe, where the window and vhsphys look first. A user who has ffmpeg already can untick
; the task; the PATH is then used.

#if Ver < EncodeVer(6, 5, 0)
  #error Inno Setup 6.5 or later is needed (ArchiveExtraction)
#endif

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef PackageDir
  #error Give the package folder: /DPackageDir=<folder>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif
#ifndef OutputBaseFilename
  #define OutputBaseFilename "vhs-phys-" + AppVersion + "-windows-x86_64-setup"
#endif

#define AppName "VHS-Phys"
#define AppExe "vhs-phys.exe"
#define ProjectUrl "https://github.com/allthemalware/vhs-phys"

; To move to a newer ffmpeg: take the version and the SHA-256 of its essentials .7z from
; https://github.com/GyanD/codexffmpeg/releases (the API lists each asset's digest).
#define FfmpegVersion "9.1"
#define FfmpegFolder "ffmpeg-" + FfmpegVersion + "-essentials_build"
#define FfmpegArchive FfmpegFolder + ".7z"
#define FfmpegUrl "https://github.com/GyanD/codexffmpeg/releases/download/" + FfmpegVersion + "/" + FfmpegArchive
#define FfmpegSha256 "835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c"
#define FfmpegDownloadMb "35"

[Setup]
AppId={{139A4540-9EB6-4977-B925-A1F4C25E93DB}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=allthemalware
AppPublisherURL={#ProjectUrl}
AppSupportURL={#ProjectUrl}/issues
AppUpdatesURL={#ProjectUrl}/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Installs for the current user, so no administrator prompt; /ALLUSERS installs for everyone.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#PackageDir}\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; The ffmpeg archive is one solid block of 333 MB: the basic decoder would hold it all in memory,
; the 7-Zip library streams it.
ArchiveExtraction=enhanced
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
CloseApplications=yes
SetupLogging=yes

[Tasks]
Name: "ffmpeg"; Description: "Download ffmpeg and ffprobe {#FfmpegVersion} from gyan.dev (about {#FfmpegDownloadMb} MB; vhs-phys needs them to read and write video)"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; A new version brings a new Python bundle: nothing of the old one may stay behind.
Type: filesandordirs; Name: "{app}\_internal"

[Files]
Source: "{#PackageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{tmp}\ffmpeg\{#FfmpegFolder}\bin\ffmpeg.exe"; DestDir: "{app}"; Flags: external ignoreversion; Tasks: ffmpeg
Source: "{tmp}\ffmpeg\{#FfmpegFolder}\bin\ffprobe.exe"; DestDir: "{app}"; Flags: external ignoreversion; Tasks: ffmpeg
Source: "{tmp}\ffmpeg\{#FfmpegFolder}\LICENSE"; DestDir: "{app}"; DestName: "ffmpeg-LICENSE.txt"; Flags: external ignoreversion; Tasks: ffmpeg

[UninstallDelete]
Type: files; Name: "{app}\ffmpeg.exe"
Type: files; Name: "{app}\ffprobe.exe"
Type: files; Name: "{app}\ffmpeg-LICENSE.txt"

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[CustomMessages]
FfmpegDownloadCaption=Downloading ffmpeg
FfmpegDownloadDescription=Setup is downloading ffmpeg and ffprobe, which vhs-phys uses to read and write video.
FfmpegExtractCaption=Unpacking ffmpeg
FfmpegExtractDescription=Setup is unpacking ffmpeg and ffprobe.
FfmpegDownloadFailed=ffmpeg could not be downloaded:%n%n%1%n%nCheck the internet connection and click Install to try again, or click Back and untick "Download ffmpeg and ffprobe" to install without it.
FfmpegExtractFailed=ffmpeg could not be unpacked:%n%n%1%n%nClick Install to try again, or click Back and untick "Download ffmpeg and ffprobe" to install without it.

[Code]
var
  DownloadPage: TDownloadWizardPage;
  ExtractionPage: TExtractionWizardPage;

function OnDownloadProgress(const Url, FileName: String; const Progress, ProgressMax: Int64): Boolean;
begin
  Result := True;
end;

function OnExtractionProgress(const ArchiveName, FileName: String; const Progress, ProgressMax: Int64): Boolean;
begin
  Result := True;
end;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage(CustomMessage('FfmpegDownloadCaption'), CustomMessage('FfmpegDownloadDescription'), @OnDownloadProgress);
  DownloadPage.ShowBaseNameInsteadOfUrl := True;
  ExtractionPage := CreateExtractionPage(CustomMessage('FfmpegExtractCaption'), CustomMessage('FfmpegExtractDescription'), @OnExtractionProgress);
end;

// Downloads the pinned ffmpeg archive into the temporary folder, refusing it unless its SHA-256
// matches, and unpacks it there; the [Files] entries of the ffmpeg task then copy the programs.
function DownloadFfmpeg: Boolean;
begin
  Result := False;
  DownloadPage.Clear;
  DownloadPage.Add('{#FfmpegUrl}', '{#FfmpegArchive}', '{#FfmpegSha256}');
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      Result := True;
    except
      if DownloadPage.AbortedByUser then
        Log('The ffmpeg download was cancelled.')
      else
        SuppressibleMsgBox(FmtMessage(CustomMessage('FfmpegDownloadFailed'), [GetExceptionMessage]), mbCriticalError, MB_OK, IDOK);
    end;
  finally
    DownloadPage.Hide;
  end;
  if not Result then
    Exit;

  Result := False;
  ExtractionPage.Clear;
  ExtractionPage.Add(ExpandConstant('{tmp}\{#FfmpegArchive}'), ExpandConstant('{tmp}\ffmpeg'), True);
  ExtractionPage.Show;
  try
    try
      ExtractionPage.Extract;
      Result := True;
    except
      if ExtractionPage.AbortedByUser then
        Log('Unpacking ffmpeg was cancelled.')
      else
        SuppressibleMsgBox(FmtMessage(CustomMessage('FfmpegExtractFailed'), [GetExceptionMessage]), mbCriticalError, MB_OK, IDOK);
    end;
  finally
    ExtractionPage.Hide;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpReady) and WizardIsTaskSelected('ffmpeg') then
    Result := DownloadFfmpeg;
end;
