; Instalador do PasCraft. Gerado por gerar.ps1, que informa a versão e as pastas.
; Instala só para o usuário atual: não pede senha de administrador.

#ifndef Versao
  #error Use o gerar.ps1
#endif

[Setup]
AppId={{7C1B7A53-3D0E-4C37-9B7E-5A1D2C60F8A4}
AppName=PasCraft
AppVersion={#Versao}
AppPublisher=PasCraft
AppPublisherURL=https://github.com/Rtrevisan20/PasCraft
AppSupportURL=https://github.com/Rtrevisan20/PasCraft/issues
VersionInfoVersion={#Versao}
PrivilegesRequired=lowest
DefaultDirName={autopf}\PasCraft
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\imagens\icone\pascraft.ico
UninstallDisplayIcon={app}\pascraft.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
OutputDir={#Saida}
OutputBaseFilename=PasCraft-{#Versao}-instalador

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
pt.Abrir=Mostrar o PasCraft em "Abrir com" para arquivos .lpi, .lpr, .pas e .pp
en.Abrir=Show PasCraft in "Open with" for .lpi, .lpr, .pas and .pp files

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "abrir"; Description: "{cm:Abrir}"

[Files]
Source: "{#Pasta}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[InstallDelete]
; Uma versão nova não pode misturar as bibliotecas dela com as da anterior
Type: filesandordirs; Name: "{app}\compilador"
Type: filesandordirs; Name: "{app}\source"
; As pastas até a 0.3.0
Type: filesandordirs; Name: "{app}\pascal"
Type: filesandordirs; Name: "{app}\lmx"
Type: filesandordirs; Name: "{app}\componentes\CraftDAC"
Type: files; Name: "{app}\componentes\PasCraftUI*"
Type: files; Name: "{app}\componentes\LICENSE"
Type: dirifempty; Name: "{app}\componentes"
Type: files; Name: "{app}\LICENCAS-DE-TERCEIROS.txt"

[Icons]
Name: "{autoprograms}\PasCraft"; Filename: "{app}\pascraft.exe"
Name: "{autodesktop}\PasCraft"; Filename: "{app}\pascraft.exe"; Tasks: desktopicon

[Registry]
; Só se oferece: o programa que já abre estes arquivos continua o mesmo
Root: HKCU; Subkey: "Software\Classes\PasCraft.Arquivo"; ValueType: string; ValueData: "Pascal"; Flags: uninsdeletekey; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\PasCraft.Arquivo\DefaultIcon"; ValueType: string; ValueData: "{app}\pascraft.exe,0"; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\PasCraft.Arquivo\shell\open\command"; ValueType: string; ValueData: """{app}\pascraft.exe"" ""%1"""; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\.lpi\OpenWithProgids"; ValueType: none; ValueName: "PasCraft.Arquivo"; Flags: uninsdeletevalue; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\.lpr\OpenWithProgids"; ValueType: none; ValueName: "PasCraft.Arquivo"; Flags: uninsdeletevalue; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\.pas\OpenWithProgids"; ValueType: none; ValueName: "PasCraft.Arquivo"; Flags: uninsdeletevalue; Tasks: abrir
Root: HKCU; Subkey: "Software\Classes\.pp\OpenWithProgids"; ValueType: none; ValueName: "PasCraft.Arquivo"; Flags: uninsdeletevalue; Tasks: abrir

[Run]
Filename: "{app}\pascraft.exe"; Description: "{cm:LaunchProgram,PasCraft}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; O que a IDE compila sozinha. As opções e a lista de pacotes ficam
Type: filesandordirs; Name: "{localappdata}\PasCraft\host"
Type: filesandordirs; Name: "{localappdata}\PasCraft\index"
Type: filesandordirs; Name: "{localappdata}\PasCraft\debugger"
Type: filesandordirs; Name: "{localappdata}\PasCraft\plugins"
