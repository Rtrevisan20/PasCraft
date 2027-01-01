unit CraftLog;

{$mode objfpc}{$H+}

{
  Log para qualquer programa, com ou sem janelas:

    uses CraftLog;
    ...
    Log.Info('Pedido %d gravado', [Id]);

  Sem configurar nada, grava em um arquivo .log ao lado do programa. Pode ser usado de várias
  threads. Um log que não consegue gravar não derruba o programa: o motivo fica em LastError.
}

interface

uses
  Classes, SysUtils;

type
  /// <summary>A gravidade, da menor para a maior.</summary>
  TLogLevel = (llTrace, llDebug, llInfo, llWarning, llError, llFatal);

  /// <summary>Um registro do log.</summary>
  TLogEntry = record
    Time: TDateTime;
    Level: TLogLevel;
    ThreadId: TThreadID;
    Text: UTF8String;
  end;

  TLogEvent = procedure(const aEntry: TLogEntry) of object;

  /// <summary>Para onde os registros vão. Para criar outro destino, herde e escreva o Write. O log
  /// chama um registro por vez, mesmo com várias threads.</summary>
  TLogTarget = class
  private
    FLevel: TLogLevel;
  public
    procedure Write(const aEntry: TLogEntry); virtual; abstract;
    /// <summary>Só recebe deste nível para cima. Começa em llTrace: tudo.</summary>
    property Level: TLogLevel read FLevel write FLevel;
  end;

  /// <summary>Quando começa um arquivo novo: nunca, ao chegar em MaxSize ou a cada dia.</summary>
  TLogRotation = (lrNone, lrSize, lrDaily);

  /// <summary>Grava em arquivo. Só abre, ou cria, no primeiro registro.</summary>
  TLogFile = class(TLogTarget)
  private
    FName: string;
    FStem: string;     // o nome sem a extensão, com o número quando outro programa usa o primeiro
    FCurrent: string;
    FStream: TFileStream;
    {$IFDEF LINUX}FReserved: LongInt;{$ENDIF}
    FDay: TDateTime;
    FLimit: Int64;
    FRotation: TLogRotation;
    FMaxSize: Int64;
    FMaxFiles: Integer;
    procedure SetName(const aValue: string);
    procedure SetRotation(aValue: TLogRotation);
    procedure SetMaxSize(aValue: Int64);
    procedure SetMaxFiles(aValue: Integer);
    function PathOf(const aStem: string): string;
    function TryOpen(const aName: string): Boolean;
    procedure Open(aTime: TDateTime);
    procedure Close;
    procedure Shift;
    procedure DeleteOldDays;
  public
    /// <summary>Sem nome, usa o do programa com .log, na pasta dele. Se ali não puder gravar, como em
    /// Arquivos de Programas, usa a pasta de dados da pessoa.</summary>
    constructor Create(const aFileName: string = '');
    destructor Destroy; override;
    procedure Write(const aEntry: TLogEntry); override;
    /// <summary>Apaga o que está no arquivo em uso. Os antigos ficam.</summary>
    procedure Clear;
    /// <summary>O arquivo pedido.</summary>
    property FileName: string read FName write SetName;
    /// <summary>O arquivo em uso, que pode ter a data ou um número no nome. Vazio antes do primeiro
    /// registro.</summary>
    property CurrentFile: string read FCurrent;
    /// <summary>Começa em lrSize.</summary>
    property Rotation: TLogRotation read FRotation write SetRotation;
    /// <summary>Em bytes, para lrSize. Começa em 5 MB.</summary>
    property MaxSize: Int64 read FMaxSize write SetMaxSize;
    /// <summary>Quantos arquivos ficam, contando o atual. Os mais antigos são apagados. Começa em 5; 0
    /// guarda todos os dias no lrDaily e vale como 1 no lrSize.</summary>
    property MaxFiles: Integer read FMaxFiles write SetMaxFiles;
  end;

  /// <summary>Escreve na janela do console. Sem ela, não faz nada.</summary>
  TLogConsole = class(TLogTarget)
  public
    procedure Write(const aEntry: TLogEntry); override;
  end;

  /// <summary>Manda para o depurador do Windows.</summary>
  TLogDebugger = class(TLogTarget)
  public
    procedure Write(const aEntry: TLogEntry); override;
  end;

  /// <summary>O log. Use o que já vem pronto, na função Log, ou crie outros.</summary>
  TCraftLog = class
  private
    FLock: TRTLCriticalSection;
    FTargets: TList;
    FFile: TLogFile;
    FLevel: TLogLevel;
    FEnabled: Boolean;
    FWriting: Boolean;
    FLastError: string;
    FOnEntry: TLogEvent;
    function GetLastError: string;
    procedure Add(aLevel: TLogLevel; const aText: UTF8String);
  public
    /// <summary>aFileName como no TLogFile.</summary>
    constructor Create(const aFileName: string = '');
    destructor Destroy; override;

    /// <summary>Acrescenta um destino, que passa a ser do log: é ele que libera.</summary>
    procedure AddTarget(aTarget: TLogTarget);
    /// <summary>Tira um destino e o libera. Com o FileLog, o log deixa de gravar em arquivo.</summary>
    procedure RemoveTarget(aTarget: TLogTarget);
    /// <summary>O registro deste nível seria gravado? Para não montar um texto caro à toa.</summary>
    function IsOn(aLevel: TLogLevel): Boolean;

    procedure Write(aLevel: TLogLevel; const aText: string);
    procedure Write(aLevel: TLogLevel; const aFormat: string; const aArgs: array of const);
    /// <summary>Detalhe de cada passo.</summary>
    procedure Trace(const aText: string);
    procedure Trace(const aFormat: string; const aArgs: array of const);
    /// <summary>O que ajuda a procurar um defeito.</summary>
    procedure Debug(const aText: string);
    procedure Debug(const aFormat: string; const aArgs: array of const);
    /// <summary>O que o programa fez.</summary>
    procedure Info(const aText: string);
    procedure Info(const aFormat: string; const aArgs: array of const);
    /// <summary>Algo estranho, que não impediu o programa de seguir.</summary>
    procedure Warning(const aText: string);
    procedure Warning(const aFormat: string; const aArgs: array of const);
    /// <summary>Algo que falhou.</summary>
    procedure Error(const aText: string);
    procedure Error(const aFormat: string; const aArgs: array of const);
    /// <summary>Uma exceção, com a classe, a mensagem e a pilha. Chame dentro do except: fora dele, vai
    /// sem a pilha. Os nomes e as linhas aparecem se o programa foi compilado com -gl.</summary>
    procedure Error(aError: Exception; const aText: string = '');
    /// <summary>Uma falha que impede o programa de continuar.</summary>
    procedure Fatal(const aText: string);
    procedure Fatal(const aFormat: string; const aArgs: array of const);
    /// <summary>Como o Error com exceção.</summary>
    procedure Fatal(aError: Exception; const aText: string = '');

    /// <summary>Grava deste nível para cima. Começa em llTrace: tudo.</summary>
    property Level: TLogLevel read FLevel write FLevel;
    /// <summary>False para tudo.</summary>
    property Enabled: Boolean read FEnabled write FEnabled;
    /// <summary>O arquivo, para mudar o nome ou quando ele troca. Nil depois de removido.</summary>
    property FileLog: TLogFile read FFile;
    /// <summary>Por que o último registro que falhou não foi gravado.</summary>
    property LastError: string read GetLastError;
    /// <summary>A cada registro, na thread que o escreveu. Para mostrar na tela o que vem de outras
    /// threads, passe por TThread.Queue.</summary>
    property OnEntry: TLogEvent read FOnEntry write FOnEntry;
  end;

/// <summary>O log do programa, já pronto para usar.</summary>
function Log: TCraftLog;

/// <summary>O registro como vai para o arquivo: data, nível, thread e texto. As outras linhas de um texto
/// ficam recuadas, para ninguém as confundir com outro registro.</summary>
function LogLine(const aEntry: TLogEntry): UTF8String;

implementation

{$IFDEF MSWINDOWS}
uses
  Windows;
{$ENDIF}
{$IFDEF LINUX}
uses
  fpwidestring, cp1252, BaseUnix, Sockets;
{$ENDIF}

const
  NAMES: array[TLogLevel] of string = ('TRACE', 'DEBUG', 'INFO ', 'WARN ', 'ERROR', 'FATAL');
  // Quantos programas podem usar o mesmo nome ao mesmo tempo
  MAX_COPIES = 9;

var
  Default: TCraftLog;

function Log: TCraftLog;
begin
  Result := Default;
end;

function IsUtf8(const aText: RawByteString): Boolean;
var
  i, Left: Integer;
  B: Byte;
begin
  Left := 0;
  for i := 1 to Length(aText) do
  begin
    B := Ord(aText[i]);
    if Left > 0 then
    begin
      if B and $C0 <> $80 then
        Exit(False);
      Dec(Left);
    end
    else if B >= $80 then
      case B of
        $C2..$DF: Left := 1;
        $E0..$EF: Left := 2;
        $F0..$F4: Left := 3;
      else
        Exit(False);
      end;
  end;
  Result := Left = 0;
end;

{ Um texto escrito no código já está em UTF-8, mas em um programa de console o FPC o marca com a página do
  Windows. Por isso vale o que os bytes dizem, e só o resto é convertido. }
function ToUtf8(const aText: string): UTF8String;
var
  Raw: RawByteString;
  Page: TSystemCodePage;
begin
  Raw := aText;
  UniqueString(Raw);
  if not IsUtf8(Raw) then
  begin
    Page := StringCodePage(Raw);
    if Page = CP_ACP then
      Page := DefaultSystemCodePage;
    // Um programa com janelas marca tudo como UTF-8, e este texto não é
    if Page = CP_UTF8 then
      Page := {$IFDEF MSWINDOWS}GetACP{$ELSE}1252{$ENDIF};
    SetCodePage(Raw, Page, False);
    SetCodePage(Raw, CP_UTF8, True);
  end;
  SetCodePage(Raw, CP_UTF8, False);
  Result := Raw;
end;

{ O texto com as linhas a mais recuadas. Sem as funções do SysUtils, que trabalham com string e mudariam
  os acentos em um programa de console. }
function Indent(const aText: UTF8String): UTF8String;
var
  i, Last, Start: Integer;
begin
  Last := Length(aText);
  while (Last > 0) and (aText[Last] <= ' ') do
    Dec(Last);
  Result := '';
  Start := 1;
  i := 1;
  while i <= Last do
  begin
    if aText[i] in [#10, #13] then
    begin
      Result := Result + Copy(aText, Start, i - Start) + LineEnding + '    ';
      if (aText[i] = #13) and (i < Last) and (aText[i + 1] = #10) then
        Inc(i);
      Start := i + 1;
    end;
    Inc(i);
  end;
  Result := Result + Copy(aText, Start, Last - Start + 1);
end;

{ O caminho do programa. No Windows o ParamStr vem na codificação do sistema, e um programa que usa
  UTF-8 leria errado um nome com acento }
function ProgramFile: string;
{$IFDEF WINDOWS}
var
  Path: array[0..32767] of WideChar;
  Name: UnicodeString;
begin
  SetString(Name, PWideChar(@Path[0]), GetModuleFileNameW(0, @Path[0], Length(Path)));
  Result := string(Name);
end;
{$ELSE}
begin
  Result := ParamStr(0);
end;
{$ENDIF}

function LogLine(const aEntry: TLogEntry): UTF8String;
var
  Start: UTF8String;
begin
  Start := FormatDateTime('yyyy"-"mm"-"dd hh":"nn":"ss"."zzz', aEntry.Time) + ' '
    + NAMES[aEntry.Level] + ' [' + IntToStr(PtrUInt(aEntry.ThreadId)) + '] ';
  Result := Start + Indent(aEntry.Text);
end;

{ TLogFile }

constructor TLogFile.Create(const aFileName: string);
begin
  inherited Create;
  FRotation := lrSize;
  FMaxSize := 5 * 1024 * 1024;
  FMaxFiles := 5;
  SetName(aFileName);
end;

destructor TLogFile.Destroy;
begin
  Close;
  inherited Destroy;
end;

procedure TLogFile.Close;
begin
  {$IFDEF LINUX}
  if FStream <> nil then
    fpClose(FReserved);
  {$ENDIF}
  FreeAndNil(FStream);
  FCurrent := '';
end;

procedure TLogFile.SetName(const aValue: string);
begin
  Close;
  if aValue = '' then
    FName := ChangeFileExt(ProgramFile, '.log')
  else
    FName := ExpandFileName(aValue);
end;

procedure TLogFile.SetRotation(aValue: TLogRotation);
begin
  if aValue = FRotation then
    Exit;
  Close;
  FRotation := aValue;
end;

procedure TLogFile.SetMaxSize(aValue: Int64);
begin
  FMaxSize := aValue;
  FLimit := aValue;
end;

procedure TLogFile.SetMaxFiles(aValue: Integer);
begin
  if aValue < 0 then
    aValue := 0;
  FMaxFiles := aValue;
end;

function TLogFile.PathOf(const aStem: string): string;
begin
  Result := aStem;
  if FRotation = lrDaily then
    Result := Result + FormatDateTime('"-"yyyy"-"mm"-"dd', FDay);
  Result := Result + ExtractFileExt(FName);
end;

{$IFDEF LINUX}
{ No Linux, o fmShareDenyWrite deixa dois programas gravarem no mesmo arquivo, e uma trava no arquivo
  depende do disco em que ele está. Esta reserva um nome no sistema, feito do disco e do número do
  arquivo. Quem lê não a percebe, e ela some com o programa. Devolve -1 se já há quem grave. }
function ReserveFile(aHandle: THandle): cint;
const
  SOCK_CLOEXEC = $80000; // um programa aberto por este não a herda
var
  Info: TStat;
  Address: sockaddr_un;
  Name: string;
begin
  Result := -1;
  if fpFStat(aHandle, Info) <> 0 then
    Exit;
  Name := Format('CraftLog-%d-%d', [Int64(Info.st_dev), Int64(Info.st_ino)]);
  FillChar(Address, SizeOf(Address), 0);
  Address.sun_family := AF_UNIX;
  // O zero no começo diz que não é um arquivo
  Move(Name[1], Address.sun_path[1], Length(Name));
  Result := fpSocket(AF_UNIX, SOCK_DGRAM or SOCK_CLOEXEC, 0);
  if (Result >= 0)
    and (fpBind(Result, @Address, SizeOf(Address.sun_family) + 1 + Length(Name)) <> 0) then
  begin
    fpClose(Result);
    Result := -1;
  end;
end;
{$ENDIF}

function TLogFile.TryOpen(const aName: string): Boolean;
var
  Mode: Word;
begin
  Mode := fmCreate;
  if FileExists(aName) then
    Mode := fmOpenReadWrite;
  try
    // Outros podem ler enquanto o programa grava
    FStream := TFileStream.Create(aName, Mode or fmShareDenyWrite);
    FStream.Seek(0, soEnd);
  except
    on EStreamError do
      FreeAndNil(FStream);
  end;
  {$IFDEF LINUX}
  if FStream <> nil then
  begin
    FReserved := ReserveFile(FStream.Handle);
    if FReserved < 0 then
      FreeAndNil(FStream);
  end;
  {$ENDIF}
  Result := FStream <> nil;
  if Result then
    FCurrent := aName;
end;

procedure TLogFile.Open(aTime: TDateTime);

  // O programa aberto duas vezes: cada um com o seu arquivo
  function OpenIn(const aStem: string): Boolean;
  var
    i: Integer;
  begin
    Result := ForceDirectories(ExtractFileDir(aStem));
    if not Result then
      Exit;
    for i := 1 to MAX_COPIES do
    begin
      FStem := aStem;
      if i > 1 then
        FStem := aStem + '-' + IntToStr(i);
      if TryOpen(PathOf(FStem)) then
        Exit;
      // Nem criar um novo deu: o problema é a pasta
      if not FileExists(PathOf(FStem)) then
        Break;
    end;
    Result := False;
  end;

var
  Stem: string;
begin
  FDay := Trunc(aTime);
  FLimit := FMaxSize;
  Stem := ChangeFileExt(FName, '');
  if OpenIn(Stem) then
  begin
    if FRotation = lrDaily then
      DeleteOldDays;
    Exit;
  end;
  if SameFileName(FName, ChangeFileExt(ProgramFile, '.log'))
    and OpenIn(IncludeTrailingPathDelimiter(GetAppConfigDir(False)) + ExtractFileName(Stem)) then
  begin
    if FRotation = lrDaily then
      DeleteOldDays;
    Exit;
  end;
  raise EFOpenError.Create('Não foi possível gravar em ' + FName);
end;

{ app.log vira app.1.log, app.1.log vira app.2.log, e o último sai. }
procedure TLogFile.Shift;
var
  Ext, Current: string;
  i: Integer;
begin
  Ext := ExtractFileExt(FName);
  Current := FCurrent;
  Close;
  if FMaxFiles <= 1 then
    SysUtils.DeleteFile(Current)
  else
  begin
    SysUtils.DeleteFile(FStem + '.' + IntToStr(FMaxFiles - 1) + Ext);
    for i := FMaxFiles - 2 downto 1 do
      SysUtils.RenameFile(FStem + '.' + IntToStr(i) + Ext, FStem + '.' + IntToStr(i + 1) + Ext);
    SysUtils.RenameFile(Current, FStem + '.1' + Ext);
  end;
  if not TryOpen(Current) then
    raise EFOpenError.Create('Não foi possível gravar em ' + Current);
  // Com o arquivo preso por outro programa, segue nele e só tenta de novo mais adiante
  FLimit := FStream.Size + FMaxSize;
end;

procedure TLogFile.DeleteOldDays;
var
  Names: TStringList;
  Found: TSearchRec;
  Stem, Day: string;
  Time: TDateTime;
  Format: TFormatSettings;
begin
  if FMaxFiles = 0 then
    Exit;
  Format := DefaultFormatSettings;
  Format.DateSeparator := '-';
  Format.ShortDateFormat := 'yyyy-mm-dd';
  Stem := ExtractFileName(FStem) + '-';
  Names := TStringList.Create;
  try
    if FindFirst(FStem + '-*' + ExtractFileExt(FName), faAnyFile and not faDirectory, Found) = 0 then
    try
      repeat
        // Só o que tem uma data inteira no nome: o resto não é deste log
        Day := Copy(ChangeFileExt(Found.Name, ''), Length(Stem) + 1, MaxInt);
        if (Length(Day) = 10) and TryStrToDate(Day, Time, Format)
          and (FormatDateTime('yyyy"-"mm"-"dd', Time) = Day) then
          Names.Add(Day);
      until FindNext(Found) <> 0;
    finally
      SysUtils.FindClose(Found);
    end;
    Names.Sort;
    while Names.Count > FMaxFiles do
    begin
      SysUtils.DeleteFile(FStem + '-' + Names[0] + ExtractFileExt(FName));
      Names.Delete(0);
    end;
  finally
    Names.Free;
  end;
end;

procedure TLogFile.Write(const aEntry: TLogEntry);
var
  Line: UTF8String;
begin
  Line := LogLine(aEntry) + LineEnding;
  if (FStream <> nil) and (FRotation = lrDaily) and (Trunc(aEntry.Time) > FDay) then
    Close;
  if FStream = nil then
    Open(aEntry.Time);
  if (FRotation = lrSize) and (FMaxSize > 0) and (FStream.Size > 0)
    and (FStream.Size + Length(Line) > FLimit) then
    Shift;
  FStream.WriteBuffer(Line[1], Length(Line));
end;

procedure TLogFile.Clear;
begin
  if FStream = nil then
    Open(Now);
  FStream.Size := 0;
  FStream.Position := 0;
  FLimit := FMaxSize;
end;

{ TLogConsole }

procedure TLogConsole.Write(const aEntry: TLogEntry);
begin
  if not IsConsole then
    Exit;
  WriteLn(LogLine(aEntry));
  System.Flush(Output);
end;

{ TLogDebugger }

procedure TLogDebugger.Write(const aEntry: TLogEntry);
begin
  {$IFDEF MSWINDOWS}
  OutputDebugStringW(PWideChar(UTF8Decode(LogLine(aEntry))));
  {$ENDIF}
end;

{ TCraftLog }

constructor TCraftLog.Create(const aFileName: string);
begin
  inherited Create;
  InitCriticalSection(FLock);
  FTargets := TList.Create;
  FEnabled := True;
  FFile := TLogFile.Create(aFileName);
  FTargets.Add(FFile);
end;

destructor TCraftLog.Destroy;
var
  i: Integer;
begin
  for i := 0 to FTargets.Count - 1 do
    TObject(FTargets[i]).Free;
  FTargets.Free;
  DoneCriticalSection(FLock);
  inherited Destroy;
end;

procedure TCraftLog.AddTarget(aTarget: TLogTarget);
begin
  EnterCriticalSection(FLock);
  try
    if FTargets.IndexOf(aTarget) < 0 then
      FTargets.Add(aTarget);
  finally
    LeaveCriticalSection(FLock);
  end;
end;

procedure TCraftLog.RemoveTarget(aTarget: TLogTarget);
begin
  EnterCriticalSection(FLock);
  try
    if FTargets.Remove(aTarget) < 0 then
      Exit;
    if aTarget = FFile then
      FFile := nil;
    aTarget.Free;
  finally
    LeaveCriticalSection(FLock);
  end;
end;

function TCraftLog.IsOn(aLevel: TLogLevel): Boolean;
begin
  Result := FEnabled and (aLevel >= FLevel);
end;

function TCraftLog.GetLastError: string;
begin
  EnterCriticalSection(FLock);
  try
    Result := FLastError;
  finally
    LeaveCriticalSection(FLock);
  end;
end;

procedure TCraftLog.Add(aLevel: TLogLevel; const aText: UTF8String);
var
  Entry: TLogEntry;
  i: Integer;
begin
  Entry.Level := aLevel;
  Entry.ThreadId := GetCurrentThreadId;
  Entry.Text := aText;
  EnterCriticalSection(FLock);
  try
    // Um destino que escreve no próprio log não pode chamar a si mesmo sem parar
    if FWriting then
      Exit;
    FWriting := True;
    try
      // Aqui dentro, para os horários ficarem em ordem
      Entry.Time := Now;
      for i := 0 to FTargets.Count - 1 do
        if aLevel >= TLogTarget(FTargets[i]).Level then
        try
          TLogTarget(FTargets[i]).Write(Entry);
        except
          on E: Exception do
            FLastError := E.Message;
        end;
    finally
      FWriting := False;
    end;
  finally
    LeaveCriticalSection(FLock);
  end;
  // Fora da trava: quem recebe pode esperar por outra thread, que também usa o log
  if Assigned(FOnEntry) then
    FOnEntry(Entry);
end;

procedure TCraftLog.Write(aLevel: TLogLevel; const aText: string);
begin
  if IsOn(aLevel) then
    Add(aLevel, ToUtf8(aText));
end;

procedure TCraftLog.Write(aLevel: TLogLevel; const aFormat: string; const aArgs: array of const);
var
  Text: string;
begin
  if not IsOn(aLevel) then
    Exit;
  try
    Text := Format(aFormat, aArgs);
  except
    // Um %d com um texto, por exemplo: perder o registro seria pior
    on E: EConvertError do
      Text := aFormat + ' (' + E.Message + ')';
  end;
  Add(aLevel, ToUtf8(Text));
end;

{ A classe, a mensagem e a pilha. }
function Describe(aError: Exception; const aText: string): UTF8String;

  procedure AddFrame(aAddress: CodePointer);
  var
    Line: UTF8String;
  begin
    Line := ToUtf8(Trim(BackTraceStrFunc(aAddress)));
    Result := Result + #10 + Line;
  end;

var
  i: Integer;
  Name: UTF8String;
begin
  Name := aError.ClassName + ': ';
  Result := Name + ToUtf8(aError.Message);
  if aText <> '' then
    Result := ToUtf8(aText) + ': ' + Result;
  if ExceptObject <> aError then
    Exit;
  AddFrame(ExceptAddr);
  for i := 0 to ExceptFrameCount - 1 do
    AddFrame(ExceptFrames[i]);
end;

procedure TCraftLog.Error(aError: Exception; const aText: string);
begin
  if IsOn(llError) then
    Add(llError, Describe(aError, aText));
end;

procedure TCraftLog.Fatal(aError: Exception; const aText: string);
begin
  if IsOn(llFatal) then
    Add(llFatal, Describe(aError, aText));
end;

procedure TCraftLog.Trace(const aText: string);
begin
  Write(llTrace, aText);
end;

procedure TCraftLog.Trace(const aFormat: string; const aArgs: array of const);
begin
  Write(llTrace, aFormat, aArgs);
end;

procedure TCraftLog.Debug(const aText: string);
begin
  Write(llDebug, aText);
end;

procedure TCraftLog.Debug(const aFormat: string; const aArgs: array of const);
begin
  Write(llDebug, aFormat, aArgs);
end;

procedure TCraftLog.Info(const aText: string);
begin
  Write(llInfo, aText);
end;

procedure TCraftLog.Info(const aFormat: string; const aArgs: array of const);
begin
  Write(llInfo, aFormat, aArgs);
end;

procedure TCraftLog.Warning(const aText: string);
begin
  Write(llWarning, aText);
end;

procedure TCraftLog.Warning(const aFormat: string; const aArgs: array of const);
begin
  Write(llWarning, aFormat, aArgs);
end;

procedure TCraftLog.Error(const aText: string);
begin
  Write(llError, aText);
end;

procedure TCraftLog.Error(const aFormat: string; const aArgs: array of const);
begin
  Write(llError, aFormat, aArgs);
end;

procedure TCraftLog.Fatal(const aText: string);
begin
  Write(llFatal, aText);
end;

procedure TCraftLog.Fatal(const aFormat: string; const aArgs: array of const);
begin
  Write(llFatal, aFormat, aArgs);
end;

initialization
  Default := TCraftLog.Create;

finalization
  FreeAndNil(Default);

end.
