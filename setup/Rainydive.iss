[Setup]
AppId=Rainydive.RainyStudio
AppName=Rainydive
AppVersion=0.16 Beta 1
AppPublisher=RAINY STUDIO
AppSupportURL=mailto:business@rainy.studio
AppComments=RAINY STUDIO | business@rainy.studio | 90220101
VersionInfoCompany=RAINY STUDIO
VersionInfoVersion=0.16.0.1
VersionInfoDescription=Rainydive • RAINY STUDIO
DefaultDirName={localappdata}\Programs\Rainydive
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardStyle=modern
WizardSizePercent=115
SetupIconFile=..\target\Rainydive.ico
UninstallDisplayIcon={app}\rainydive.exe
OutputDir=..
OutputBaseFilename=Rainydive-Setup-x64
Compression=lzma2/fast
SolidCompression=no
CloseApplications=yes
[Types]
Name: "full"; Description: "Бүрэн • 4 загвар, хоолой ялгах"
Name: "mini"; Description: "Үндсэн • Whisper MN Q5"
Name: "custom"; Description: "Өөрөө сонгох"; Flags: iscustom
[Components]
Name: "core"; Description: "Rainydive • Монгол яриа"; Types: full mini custom; Flags: fixed
Name: "extra"; Description: "Нэмэлт хөдөлгүүр ба хоолой ялгах"; Types: full
Name: "extra\moon"; Description: "Moonshine MN"; Types: full
Name: "extra\base"; Description: "Whisper Base MN"; Types: full
Name: "extra\small"; Description: "Whisper Small MN ONNX"; Types: full
[Files]
Source: "..\dist\*"; DestDir: "{app}"; Flags: ignoreversion; Components: core
Source: "..\local\*"; Excludes: "\moon\*,\mn-whisper-base\*,\mn-whisper-small\*"; DestDir: "{app}\local"; Flags: ignoreversion recursesubdirs createallsubdirs; Components: extra
Source: "..\local\moon\*"; DestDir: "{app}\local\moon"; Flags: ignoreversion recursesubdirs; Components: extra\moon
Source: "..\local\mn-whisper-base\*"; DestDir: "{app}\local\mn-whisper-base"; Flags: ignoreversion recursesubdirs; Components: extra\base
Source: "..\local\mn-whisper-small\*"; DestDir: "{app}\local\mn-whisper-small"; Flags: ignoreversion recursesubdirs; Components: extra\small
[Icons]
Name: "{autoprograms}\Rainydive"; Filename: "{app}\rainydive.exe"; Parameters: "--hands-free"
Name: "{autodesktop}\Rainydive"; Filename: "{app}\rainydive.exe"; Parameters: "--hands-free"
[Run]
Filename: "{app}\rainydive.exe"; Parameters: "--hands-free"; Description: "Rainydive нээх • микрофон асаана"; Flags: nowait postinstall skipifsilent unchecked
[Messages]
WelcomeLabel1=Rainydive
WelcomeLabel2=Монгол хэлээр компьютероо удирдаарай.%n%nЯриаг таны компьютер дээр боловсруулна. Нэмэлт загварууд болон хоолой таних боломжоо дараагийн алхамд сонгоорой.%n%nRAINY STUDIO%n business@rainy.studio%n 90220101
FinishedHeadingLabel=Rainydive бэлэн боллоо
FinishedLabelNoIcons=RAINY STUDIO  •  business@rainy.studio  •  90220101
ButtonNext=Үргэлжлүүлэх >
ButtonBack=< Буцах
ButtonInstall=Суулгах
ButtonCancel=Цуцлах
ButtonFinish=Дуусгах

[Code]
procedure InitializeWizard();
begin
  WizardForm.WelcomeLabel1.Font.Name := 'Segoe UI';
  WizardForm.WelcomeLabel1.Font.Size := 24;
  WizardForm.WelcomeLabel1.Font.Color := $FF4617;
  WizardForm.WelcomeLabel2.Font.Name := 'Segoe UI';
  WizardForm.WelcomeLabel2.Font.Size := 11;
  WizardForm.WelcomeLabel2.Font.Color := $44240F;
  WizardForm.WizardBitmapImage.Visible := False;
  WizardForm.WizardBitmapImage2.Visible := False;
  WizardForm.WelcomeLabel1.Left := ScaleX(40);
  WizardForm.WelcomeLabel2.Left := ScaleX(40);
  WizardForm.WelcomeLabel2.Width := WizardForm.ClientWidth - ScaleX(80);
  WizardForm.FinishedHeadingLabel.Left := ScaleX(40);
  WizardForm.FinishedLabel.Left := ScaleX(40);
end;
