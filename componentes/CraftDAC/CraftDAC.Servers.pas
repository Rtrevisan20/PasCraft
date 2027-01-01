unit CraftDAC.Servers;

{$mode objfpc}{$H+}

{ Model: os drivers dos bancos que rodam em um servidor. }

interface

uses
  {$IFDEF WINDOWS}Windows,{$ENDIF} Classes, SysUtils, DB, sqldb, pqconnection, ibconnection,
  mysql57conn, postgres3dyn, ibase60dyn, mysql57dyn, CraftDAC.Driver, CraftDAC.Trace;

type

  { TCDServerOptions }

  /// <summary>As opções do PostgreSQL, do Firebird e do MySQL.</summary>
  TCDServerOptions = class(TPersistent)
  private
    FConnectTimeout, FLockTimeout: Integer;
    FLibraryFile: String;
  public
    constructor Create;
    procedure Assign(Source: TPersistent); override;
  published
    /// <summary>Quanto esperar para conectar, em segundos. O Firebird não tem este
    /// limite.</summary>
    property ConnectTimeout: Integer read FConnectTimeout write FConnectTimeout default 15;
    /// <summary>Quanto esperar, em segundos, por um registro que outro programa está
    /// mudando.</summary>
    property LockTimeout: Integer read FLockTimeout write FLockTimeout default 10;
    /// <summary>Onde está a DLL do banco. Vazio procura ao lado do programa e no PATH.</summary>
    property LibraryFile: String read FLibraryFile write FLibraryFile;
  end;

  { TCDServerDriver }

  TCDServerDriver = class(TCDDriver)
  protected
    FOptions: TCDServerOptions;
    procedure CheckOptions(const ASettings: TCDSettings);
    procedure FindLibrary;
    function KindOf(ACode: Integer; const AState: String): TCDErrorKind; virtual; abstract;
    // As DLLs que servem, da preferida para a outra
    function LibraryNames: TStringArray; virtual; abstract;
    // De quem é a DLL, para a mensagem de erro
    function ProductName: String; virtual; abstract;
    function LoadedLibrary: String; virtual; abstract;
    procedure LoadLibrary(const AFile: String); virtual; abstract;
  public
    constructor Create(AOptions: TCDServerOptions);
    function LockClause: String; override;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): ECDDatabaseError;
      override;
  end;

  { TCDPostgreSQLDriver }

  TCDPostgreSQLDriver = class(TCDServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TCDErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TCDSettings); override;
    // O conector gasta uma conexão do servidor por comando preparado
    procedure Release(ANative: TSQLConnection; ACursor: TSQLCursor); override;
  end;

  { TCDFirebirdDriver }

  TCDFirebirdDriver = class(TCDServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TCDErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TCDSettings); override;
    procedure PrepareTransaction(ATransaction: TSQLTransaction); override;
    function LockClause: String; override;
    function PingSQL: String; override;
  end;

  { TCDMySQLDriver }

  TCDMySQLDriver = class(TCDServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TCDErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TCDSettings); override;
    function BackslashEscapes: Boolean; override;
    function OpenSQL: String; override;
  end;

implementation

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele.
// Um método que outra classe ou um evento define nem sempre usa todos os parâmetros
{$WARN 5024 OFF}

type
  // Os conectores do SQLdb dizem que um comando preparado acaba junto com a transação, e por isso
  // não deixam uma consulta continuar aberta. Nestes dois bancos ele continua valendo.
  // O FPC 3.2.2 ainda não tem essas opções.

  TCDNativePostgreSQL = class(TPQConnection)
  {$IF FPC_FULLVERSION < 30204}
  protected
    function RollBack(ATransaction: TSQLHandle): Boolean; override;
    procedure UnPrepareStatement(ACursor: TSQLCursor); override;
  {$ENDIF}
  public
    constructor Create(AOwner: TComponent); override;
    procedure Release(ACursor: TSQLCursor);
  end;

  TCDNativeFirebird = class(TIBConnection)
  public
    constructor Create(AOwner: TComponent); override;
  end;

  { TCDTracedPostgreSQL }

  TCDTracedPostgreSQL = class(TCDNativePostgreSQL)
  private
    FTrace: TCDTrace;
  protected
    procedure Execute(ACursor: TSQLCursor; ATransaction: TSQLTransaction; AParams: TParams); override;
    function Fetch(ACursor: TSQLCursor): Boolean; override;
    procedure PrepareStatement(ACursor: TSQLCursor; ATransaction: TSQLTransaction; ASQL: String;
      AParams: TParams); override;
    procedure UnPrepareStatement(ACursor: TSQLCursor); override;
  public
    constructor Create(AOwner: TComponent; ATrace: TCDTrace); reintroduce;
  end;

  { TCDTracedFirebird }

  TCDTracedFirebird = class(TCDNativeFirebird)
  private
    FTrace: TCDTrace;
  protected
    procedure Execute(ACursor: TSQLCursor; ATransaction: TSQLTransaction; AParams: TParams); override;
    function Fetch(ACursor: TSQLCursor): Boolean; override;
    procedure PrepareStatement(ACursor: TSQLCursor; ATransaction: TSQLTransaction; ASQL: String;
      AParams: TParams); override;
    procedure UnPrepareStatement(ACursor: TSQLCursor); override;
  public
    constructor Create(AOwner: TComponent; ATrace: TCDTrace); reintroduce;
  end;

  { TCDTracedMySQL }

  TCDTracedMySQL = class(TMySQL57Connection)
  private
    FTrace: TCDTrace;
  protected
    procedure Execute(ACursor: TSQLCursor; ATransaction: TSQLTransaction; AParams: TParams); override;
    function Fetch(ACursor: TSQLCursor): Boolean; override;
    procedure PrepareStatement(ACursor: TSQLCursor; ATransaction: TSQLTransaction; ASQL: String;
      AParams: TParams); override;
    procedure UnPrepareStatement(ACursor: TSQLCursor); override;
  public
    constructor Create(AOwner: TComponent; ATrace: TCDTrace); reintroduce;
  end;

constructor TCDTracedPostgreSQL.Create(AOwner: TComponent; ATrace: TCDTrace);
begin
  FTrace := ATrace;
  inherited Create(AOwner);
end;

{$macro on}
{$define CDTraced := TCDTracedPostgreSQL}
{$I CraftDAC.Trace.inc}

constructor TCDTracedFirebird.Create(AOwner: TComponent; ATrace: TCDTrace);
begin
  FTrace := ATrace;
  inherited Create(AOwner);
end;

{$macro on}
{$define CDTraced := TCDTracedFirebird}
{$I CraftDAC.Trace.inc}

constructor TCDTracedMySQL.Create(AOwner: TComponent; ATrace: TCDTrace);
begin
  FTrace := ATrace;
  inherited Create(AOwner);
end;

{$macro on}
{$define CDTraced := TCDTracedMySQL}
{$I CraftDAC.Trace.inc}

constructor TCDNativePostgreSQL.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  {$IF FPC_FULLVERSION >= 30204}
  FConnOptions := FConnOptions - [sqCommitEndsPrepared, sqRollbackEndsPrepared];
  {$ENDIF}
end;

{$IF FPC_FULLVERSION < 30204}
// Com o servidor fora do ar, o conector do FPC 3.2.2 manda comandos para limpar a conexão, e o erro
// deles deixa a limpeza pela metade. Nesse caso basta limpar deste lado.
type
  TCursorAccess = class(TPQCursor);
  TTransactionAccess = class(TPQTrans);

procedure TCDNativePostgreSQL.UnPrepareStatement(ACursor: TSQLCursor);
var
  C: TCursorAccess;
begin
  C := TCursorAccess(ACursor);
  if (C.tr = nil) or (PQstatus(TTransactionAccess(C.tr).PGConn) <> CONNECTION_BAD) then
  begin
    inherited UnPrepareStatement(ACursor);
    Exit;
  end;
  PQclear(C.res);
  C.res := nil;
  C.FPrepared := False;
end;

function TCDNativePostgreSQL.RollBack(ATransaction: TSQLHandle): Boolean;
var
  Cursors: TList;
  I: Integer;
  T: TTransactionAccess;
begin
  T := TTransactionAccess(ATransaction);
  if PQstatus(T.PGConn) <> CONNECTION_BAD then
    Exit(inherited RollBack(ATransaction));
  Cursors := T.FList.LockList;
  try
    for I := 0 to Cursors.Count - 1 do
    begin
      UnPrepareStatement(TSQLCursor(Cursors[I]));
      TCursorAccess(Cursors[I]).tr := nil;
    end;
    Cursors.Clear;
  finally
    T.FList.UnlockList;
  end;
  ReleaseConnection(T.PGConn, False);
  Result := True;
end;
{$ENDIF}

procedure TCDNativePostgreSQL.Release(ACursor: TSQLCursor);
begin
  UnPrepareStatement(ACursor);
end;

constructor TCDNativeFirebird.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  {$IF FPC_FULLVERSION >= 30204}
  FConnOptions := FConnOptions - [sqCommitEndsPrepared, sqRollbackEndsPrepared];
  {$ENDIF}
end;

{ TCDServerOptions }

constructor TCDServerOptions.Create;
begin
  inherited Create;
  FConnectTimeout := 15;
  FLockTimeout := 10;
end;

procedure TCDServerOptions.Assign(Source: TPersistent);
begin
  if Source is TCDServerOptions then
  begin
    FConnectTimeout := TCDServerOptions(Source).FConnectTimeout;
    FLockTimeout := TCDServerOptions(Source).FLockTimeout;
    FLibraryFile := TCDServerOptions(Source).FLibraryFile;
  end
  else
    inherited Assign(Source);
end;

{ TCDServerDriver }

constructor TCDServerDriver.Create(AOptions: TCDServerOptions);
begin
  inherited Create;
  FOptions := AOptions;
end;

procedure TCDServerDriver.CheckOptions(const ASettings: TCDSettings);
begin
  if Trim(ASettings.DatabaseName) = '' then
    raise ECDDatabaseError.Create(ekOption, 'Informe o nome do banco em DatabaseName');
  if (FOptions.ConnectTimeout < 1) or (FOptions.LockTimeout < 1) then
    raise ECDDatabaseError.Create(ekOption, 'ConnectTimeout e LockTimeout precisam ser de 1 segundo ou mais');
  if (ASettings.Port < 0) or (ASettings.Port > 65535) then
    raise ECDDatabaseError.Create(ekOption, 'A porta vai de 1 a 65535, ou 0 para a usual');
end;

procedure TCDServerDriver.FindLibrary;
var
  Chosen, Name, Tried: String;

  function Works(const AFile: String): Boolean;
  begin
    Tried := Tried + LineEnding + '  ' + AFile;
    {$IFDEF WINDOWS}
    // A DLL costuma precisar de outras que estão na pasta dela, e não na do programa
    if ExtractFilePath(AFile) <> '' then
      LoadLibraryExW(PWideChar(UnicodeString(AFile)), 0, LOAD_WITH_ALTERED_SEARCH_PATH);
    {$ENDIF}
    try
      // Fica carregada até o programa terminar
      LoadLibrary(AFile);
      Result := LoadedLibrary <> '';
    except
      on EInOutError do
        Result := False;
    end;
    if not Result and (ExtractFilePath(AFile) <> '') and FileExists(AFile) then
      Tried := Tried + ' (existe, mas não abriu: ela é de '
        + {$IFDEF CPU64}'64'{$ELSE}'32'{$ENDIF} + ' bits, com as outras DLLs dela na mesma pasta?)';
  end;

begin
  // Com "/" no caminho, o Windows não procura as outras DLLs na mesma pasta
  Chosen := SetDirSeparators(FOptions.LibraryFile);
  // A DLL é uma só para o programa inteiro: vale a primeira que abriu
  if LoadedLibrary <> '' then
  begin
    if (Chosen <> '') and not SameText(Chosen, LoadedLibrary) then
      raise ECDDatabaseError.Create(ekLibrary, 'O programa já está usando outra DLL deste banco: '
        + LoadedLibrary);
    Exit;
  end;
  Tried := '';
  if Chosen <> '' then
  begin
    if Works(Chosen) then
      Exit;
  end
  else
  begin
    for Name in LibraryNames do
      if Works(ExtractFilePath(ParamStr(0)) + Name) then
        Exit;
    for Name in LibraryNames do
      if Works(Name) then
        Exit;
  end;
  raise ECDDatabaseError.Create(ekLibrary, 'Não consegui abrir a ' + LibraryNames[0] + ' de '
    + {$IFDEF CPU64}'64'{$ELSE}'32'{$ENDIF} + ' bits, que vem com o ' + ProductName + '.' + LineEnding
    + 'Escolha o arquivo em Server.LibraryFile (na IDE, o campo DLL da conexão), ou deixe-o ao lado '
    + 'do programa com as DLLs que ele usa. Procurei em:' + Tried);
end;

function TCDServerDriver.LockClause: String;
begin
  Result := ' for update';
end;

function TCDServerDriver.Translate(ANative: TSQLConnection; E: Exception;
  const ASQL: String): ECDDatabaseError;
var
  Code: Integer;
  Kind: TCDErrorKind;
  State, Text: String;
begin
  Code := 0;
  State := '';
  Text := E.Message;
  if E is ESQLDatabaseError then
  begin
    Code := ESQLDatabaseError(E).ErrorCode;
    State := ESQLDatabaseError(E).SQLState;
  end
  else if E is EPQDatabaseError then
  begin
    State := EPQDatabaseError(E).SQLSTATE;
    if EPQDatabaseError(E).MESSAGE_PRIMARY <> '' then
      Text := EPQDatabaseError(E).MESSAGE_PRIMARY;
    if EPQDatabaseError(E).MESSAGE_DETAIL <> '' then
      Text := Text + '. ' + EPQDatabaseError(E).MESSAGE_DETAIL;
  end;
  if not ANative.Connected then
    Kind := ekConnection
  else
    Kind := KindOf(Code, State);
  Result := ECDDatabaseError.Create(Kind, CDExplain(Kind) + ': ' + Text, Code, Text, ASQL, State);
end;

{ TCDPostgreSQLDriver }

function TCDPostgreSQLDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TCDTracedPostgreSQL.Create(AOwner, Trace);
end;

function TCDPostgreSQLDriver.LibraryNames: TStringArray;
begin
  Result := TStringArray.Create({$IFDEF WINDOWS}'libpq.dll'{$ELSE}'libpq.so.5'{$ENDIF});
end;

function TCDPostgreSQLDriver.ProductName: String;
begin
  Result := 'PostgreSQL';
end;

function TCDPostgreSQLDriver.LoadedLibrary: String;
begin
  Result := Postgres3LoadedLibrary;
end;

procedure TCDPostgreSQLDriver.LoadLibrary(const AFile: String);
begin
  InitialisePostgres3(AFile);
end;

procedure TCDPostgreSQLDriver.Prepare(ANative: TSQLConnection; const ASettings: TCDSettings);

  // O conector junta tudo em um texto só, sem proteger as aspas
  function Quoted(const AValue: String): String;
  begin
    Result := StringReplace(AValue, '\', '\\', [rfReplaceAll]);
    Result := StringReplace(Result, '''', '\''', [rfReplaceAll]);
  end;

begin
  CheckOptions(ASettings);
  FindLibrary;
  ANative.DatabaseName := Quoted(ASettings.DatabaseName);
  ANative.HostName := Quoted(ASettings.HostName);
  ANative.UserName := Quoted(ASettings.UserName);
  ANative.Password := Quoted(ASettings.Password);
  ANative.CharSet := 'UTF8';
  ANative.Params.Clear;
  ANative.Params.Add('connect_timeout=' + IntToStr(FOptions.ConnectTimeout));
  // Vai na abertura, e não em um comando, porque o conector pode abrir mais de uma conexão
  ANative.Params.Add('options=''-c lock_timeout=' + IntToStr(FOptions.LockTimeout * 1000) + '''');
  if ASettings.Port <> 0 then
    ANative.Params.Add('port=' + IntToStr(ASettings.Port));
end;

procedure TCDPostgreSQLDriver.Release(ANative: TSQLConnection; ACursor: TSQLCursor);
begin
  TCDNativePostgreSQL(ANative).Release(ACursor);
end;

function TCDPostgreSQLDriver.KindOf(ACode: Integer; const AState: String): TCDErrorKind;
begin
  case AState of
    '23505': Exit(ekUniqueKey);
    '23503': Exit(ekForeignKey);
    '23502': Exit(ekRequired);
    '23514': Exit(ekCheck);
    '25006': Exit(ekReadOnly);
    '25P02': Exit(ekTransaction);
    '40001', '40P01', '55P03': Exit(ekBusy);
    // Sem código nenhum, a resposta nem veio do servidor
    '', '57P01', '57P02', '57P03': Exit(ekConnection);
  end;
  case Copy(AState, 1, 2) of
    '08', '28', '3D': Result := ekConnection;
    '42': Result := ekSQL;
  else
    Result := ekUnknown;
  end;
end;

{ TCDFirebirdDriver }

function TCDFirebirdDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TCDTracedFirebird.Create(AOwner, Trace);
end;

function TCDFirebirdDriver.LibraryNames: TStringArray;
begin
  Result := TStringArray.Create({$IFDEF WINDOWS}'fbclient.dll'{$ELSE}'libfbclient.so.2'{$ENDIF});
end;

function TCDFirebirdDriver.ProductName: String;
begin
  Result := 'Firebird';
end;

function TCDFirebirdDriver.LoadedLibrary: String;
begin
  Result := IBaseLoadedLibrary;
end;

procedure TCDFirebirdDriver.LoadLibrary(const AFile: String);
begin
  InitialiseIBase60(AFile);
end;

procedure TCDFirebirdDriver.Prepare(ANative: TSQLConnection; const ASettings: TCDSettings);
begin
  CheckOptions(ASettings);
  FindLibrary;
  ANative.DatabaseName := ASettings.DatabaseName;
  // Sem HostName, o próprio programa abre o arquivo, se a DLL trouxer o motor junto
  ANative.HostName := ASettings.HostName;
  ANative.UserName := ASettings.UserName;
  ANative.Password := ASettings.Password;
  ANative.CharSet := 'UTF8';
  ANative.Params.Clear;
  TIBConnection(ANative).Port := ASettings.Port;
end;

procedure TCDFirebirdDriver.PrepareTransaction(ATransaction: TSQLTransaction);
begin
  ATransaction.Params.Clear;
  // O padrão dele não mostra o que os outros confirmaram depois de a transação começar
  ATransaction.Params.Add('isc_tpb_read_committed');
  ATransaction.Params.Add('isc_tpb_rec_version');
  ATransaction.Params.Add('isc_tpb_wait');
  ATransaction.Params.Add('isc_tpb_lock_timeout=' + IntToStr(FOptions.LockTimeout));
end;

function TCDFirebirdDriver.LockClause: String;
begin
  Result := ' with lock';
end;

function TCDFirebirdDriver.PingSQL: String;
begin
  Result := 'select 1 from rdb$database';
end;

function TCDFirebirdDriver.KindOf(ACode: Integer; const AState: String): TCDErrorKind;
begin
  case ACode of
    335544349, 335544665: Exit(ekUniqueKey);
    335544466: Exit(ekForeignKey);
    335544347: Exit(ekRequired);
    335544558: Exit(ekCheck);
    335544336, 335544345, 335544451, 335544510: Exit(ekBusy);
    335544361: Exit(ekReadOnly);
    335544324, 335544344, 335544375, 335544472, 335544648, 335544721, 335544726, 335544727,
      335544741, 335544856: Exit(ekConnection);
    335544569: Exit(ekSQL);
  end;
  case Copy(AState, 1, 2) of
    '08', '28': Result := ekConnection;
    '40': Result := ekBusy;
    '42': Result := ekSQL;
  else
    Result := ekUnknown;
  end;
end;

{ TCDMySQLDriver }

function TCDMySQLDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TCDTracedMySQL.Create(AOwner, Trace);
  // A DLL do MariaDB diz uma versão só dela, que o conector não conhece
  TMySQL57Connection(Result).SkipLibraryVersionCheck := True;
end;

function TCDMySQLDriver.LibraryNames: TStringArray;
begin
  Result := {$IFDEF WINDOWS}TStringArray.Create('libmariadb.dll', 'libmysql.dll')
    {$ELSE}TStringArray.Create('libmariadb.so.3', 'libmysqlclient.so.21'){$ENDIF};
end;

function TCDMySQLDriver.ProductName: String;
begin
  Result := 'MariaDB';
end;

function TCDMySQLDriver.LoadedLibrary: String;
begin
  Result := MysqlLoadedLibrary;
end;

procedure TCDMySQLDriver.LoadLibrary(const AFile: String);
begin
  InitialiseMysql(AFile);
end;

procedure TCDMySQLDriver.Prepare(ANative: TSQLConnection; const ASettings: TCDSettings);
begin
  CheckOptions(ASettings);
  FindLibrary;
  ANative.DatabaseName := ASettings.DatabaseName;
  ANative.HostName := ASettings.HostName;
  ANative.UserName := ASettings.UserName;
  ANative.Password := ASettings.Password;
  ANative.CharSet := 'utf8mb4';
  ANative.Params.Clear;
  ANative.Params.Add('MYSQL_OPT_CONNECT_TIMEOUT=' + IntToStr(FOptions.ConnectTimeout));
  if ASettings.Port <> 0 then
    ANative.Params.Add('Port=' + IntToStr(ASettings.Port));
end;

function TCDMySQLDriver.BackslashEscapes: Boolean;
begin
  Result := True;
end;

function TCDMySQLDriver.OpenSQL: String;
begin
  Result := 'set session innodb_lock_wait_timeout = ' + IntToStr(FOptions.LockTimeout);
end;

function TCDMySQLDriver.KindOf(ACode: Integer; const AState: String): TCDErrorKind;
begin
  case ACode of
    1062, 1586: Exit(ekUniqueKey);
    1216, 1217, 1451, 1452: Exit(ekForeignKey);
    1048, 1364: Exit(ekRequired);
    3819, 4025: Exit(ekCheck);
    1205, 1213, 3572: Exit(ekBusy);
    1290, 1792, 1836: Exit(ekReadOnly);
    1044, 1045, 1049, 1053, 1927, 2002, 2003, 2005, 2006, 2013, 2055: Exit(ekConnection);
  end;
  case Copy(AState, 1, 2) of
    '08', '28': Result := ekConnection;
    '42': Result := ekSQL;
  else
    Result := ekUnknown;
  end;
end;

end.
