; Installateur de Game Pulse (Inno Setup).
; Compiler : ISCC.exe /DAppVersion=1.4 installer\GamePulse.iss  (après avoir mis GamePulse.exe dans dist\)
#ifndef AppVersion
  #define AppVersion "1.4"
#endif

[Setup]
AppId={{B7A1D2C4-5E3F-4A86-9C21-6D0F7E8A1B35}
AppName=Game Pulse
AppVersion={#AppVersion}
AppVerName=Game Pulse {#AppVersion}
AppPublisher=korroaera
AppPublisherURL=https://github.com/korroaera/game-pulse
AppSupportURL=https://github.com/korroaera/game-pulse/issues
AppUpdatesURL=https://github.com/korroaera/game-pulse/releases
DefaultDirName={autopf}\Game Pulse
DefaultGroupName=Game Pulse
DisableProgramGroupPage=yes
; Sans droits administrateur par défaut : installation dans le dossier de l'utilisateur.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=GamePulse-Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\GamePulse.exe
UninstallDisplayName=Game Pulse
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Même nom que le verrou de l'application : l'installateur demande de la fermer si elle est ouverte.
AppMutex=GamePulse-single-instance
VersionInfoVersion={#AppVersion}.0.0
VersionInfoProductName=Game Pulse
VersionInfoDescription=Installateur de Game Pulse

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"
Name: "startup"; Description: "Lancer Game Pulse au démarrage de Windows"; GroupDescription: "Options :"; Flags: unchecked

[Files]
Source: "..\dist\GamePulse.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Game Pulse"; Filename: "{app}\GamePulse.exe"
Name: "{autodesktop}\Game Pulse"; Filename: "{app}\GamePulse.exe"; Tasks: desktopicon
Name: "{userstartup}\Game Pulse"; Filename: "{app}\GamePulse.exe"; Tasks: startup

[Run]
Filename: "{app}\GamePulse.exe"; Description: "Lancer Game Pulse"; Flags: nowait postinstall skipifsilent
Filename: "{app}\GamePulse.exe"; Flags: nowait; Check: RelaunchRequested

[Code]
// Mise a jour lancee depuis Game Pulse (/RELAUNCH=1) : on rouvre le programme a la fin.
function RelaunchRequested: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

// À la désinstallation, propose de supprimer aussi les réglages (jamais les enregistrements CSV).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  SettingsFolder: String;
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) then
  begin
    SettingsFolder := ExpandConstant('{userappdata}\GamePulse');
    if DirExists(SettingsFolder) then
    begin
      if MsgBox('Supprimer aussi vos réglages (thème, vue, taille, positions) ?' + #13#10 +
  'Vos enregistrements CSV dans Documents\GamePulse ne seront pas touchés.',
  mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(SettingsFolder, True, True, True);
    end;
  end;
end;