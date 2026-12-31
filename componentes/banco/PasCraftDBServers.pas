unit PasCraftDBServers;

{$mode objfpc}{$H+}

{ Model: os drivers dos bancos que rodam em um servidor. }

interface

uses
  {$IFDEF WINDOWS}Windows,{$ENDIF} Classes, SysUtils, DB, sqldb, pqconnection, ibconnection,
  mysql57conn, postgres3dyn, ibase60dyn, mysql57dyn, PasCraftDBDriver;

type

  { TPcServerOptions }

  TPcServerOptions = class(TPersistent)
  private
    FConnectTimeout, FLockTimeout: Integer;
    FLibraryFile: String;
  public
    constructor Create;
    procedure Assign(Source: TPersistent); override;
  published
    // Em segundos. O Firebird não tem este limite.
    property ConnectTimeout: Integer read FConnectTimeout write FConnectTimeout default 15;
    // Quanto esperar, em segundos, por um registro que outro programa está mudando
    property LockTimeout: Integer read FLockTimeout write FLockTimeout default 10;
    // Vazio procura ao lado do programa e no PATH
    property LibraryFile: String read FLibraryFile write FLibraryFile;
  end;

  { TPcServerDriver }

  TPcServerDriver = class(TPcDriver)
  protected
    FOptions: TPcServerOptions;
    procedure CheckOptions(const ASettings: TPcSettings);
    procedure FindLibrary;
    function KindOf(ACode: Integer; const AState: String): TPcErrorKind; virtual; abstract;
    // As DLLs que servem, da preferida para a outra
    function LibraryNames: TStringArray; virtual; abstract;
    // De quem é a DLL, para a mensagem de erro
    function ProductName: String; virtual; abstract;
    function LoadedLibrary: String; virtual; abstract;
    procedure LoadLibrary(const AFile: String); virtual; abstract;
  public
    constructor Create(AOptions: TPcServerOptions);
    function LockClause: String; override;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): EPcDatabaseError;
      override;
  end;

  { TPcPostgreSQLDriver }

  TPcPostgreSQLDriver = class(TPcServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TPcErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TPcSettings); override;
    // O conector gasta uma conexão do servidor por comando preparado
    procedure Release(ANative: TSQLConnection; ACursor: TSQLCursor); override;
  end;

  { TPcFirebirdDriver }

  TPcFirebirdDriver = class(TPcServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TPcErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TPcSettings); override;
    procedure PrepareTransaction(ATransaction: TSQLTransaction); override;
    function LockClause: String; override;
    function PingSQL: String; override;
  end;

  { TPcMySQLDriver }

  TPcMySQLDriver = class(TPcServerDriver)
  protected
    function KindOf(ACode: Integer; const AState: String): TPcErrorKind; override;
    function LibraryNames: TStringArray; override;
    function ProductName: String; override;
    function LoadedLibrary: String; override;
    procedure LoadLibrary(const AFile: String); override;
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TPcSettings); override;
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

  TPcNativePostgreSQL = class(TPQConnection)
  {$IF FPC_FULLVERSION < 30204}
  protected
    function RollBack(ATransaction: TSQLHandle): Boolean; override;
    procedure UnPrepareStatement(ACursor: TSQLCursor); override;
  {$ENDIF}
  public
    constructor Create(AOwner: TComponent); override;
    procedure Release(ACursor: TSQLCursor);
  end;

  TPcNativeFirebird = class(TIBConnection)
  public
    constructor Create(AOwner: TComponent); override;
  end;

constructor TPcNativePostgreSQL.Create(AOwner: TComponent);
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

procedure TPcNativePostgreSQL.UnPrepareStatement(ACursor: TSQLCursor);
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

function TPcNativePostgreSQL.RollBack(ATransaction: TSQLHandle): Boolean;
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

procedure TPcNativePostgreSQL.Release(ACursor: TSQLCursor);
begin
  UnPrepareStatement(ACursor);
end;

constructor TPcNativeFirebird.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  {$IF FPC_FULLVERSION >= 30204}
  FConnOptions := FConnOptions - [sqCommitEndsPrepared, sqRollbackEndsPrepared];
  {$ENDIF}
end;

{ TPcServerOptions }

constructor TPcServerOptions.Create;
begin
  inherited Create;
  FConnectTimeout := 15;
  FLockTimeout := 10;
end;

procedure TPcServerOptions.Assign(Source: TPersistent);
begin
  if Source is TPcServerOptions then
  begin
    FConnectTimeout := TPcServerOptions(Source).FConnectTimeout;
    FLockTimeout := TPcServerOptions(Source).FLockTimeout;
    FLibraryFile := TPcServerOptions(Source).FLibraryFile;
  end
  else
    inherited Assign(Source);
end;

{ TPcServerDriver }

constructor TPcServerDriver.Create(AOptions: TPcServerOptions);
begin
  inherited Create;
  FOptions := AOptions;
end;

procedure TPcServerDriver.CheckOptions(const ASettings: TPcSettings);
begin
  if Trim(ASettings.DatabaseName) = '' then
    raise EPcDatabaseError.Create(ekOption, 'Informe o nome do banco em DatabaseName');
  if (FOptions.ConnectTimeout < 1) or (FOptions.LockTimeout < 1) then
    raise EPcDatabaseError.Create(ekOption, 'ConnectTimeout e LockTimeout precisam ser de 1 segundo ou mais');
  if (ASettings.Port < 0) or (ASettings.Port > 65535) then
    raise EPcDatabaseError.Create(ekOption, 'A porta vai de 1 a 65535, ou 0 para a usual');
end;

procedure TPcServerDriver.FindLibrary;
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
      raise EPcDatabaseError.Create(ekLibrary, 'O programa já está usando outra DLL deste banco: '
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
  raise EPcDatabaseError.Create(ekLibrary, 'Não consegui abrir a ' + LibraryNames[0] + ' de '
    + {$IFDEF CPU64}'64'{$ELSE}'32'{$ENDIF} + ' bits, que vem com o ' + ProductName + '.' + LineEnding
    + 'Escolha o arquivo em Server.LibraryFile (na IDE, o campo DLL da conexão), ou deixe-o ao lado '
    + 'do programa com as DLLs que ele usa. Procurei em:' + Tried);
end;

function TPcServerDriver.LockClause: String;
begin
  Result := ' for update';
end;

function TPcServerDriver.Translate(ANative: TSQLConnection; E: Exception;
  const ASQL: String): EPcDatabaseError;
var
  Code: Integer;
  Kind: TPcErrorKind;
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
  Result := EPcDatabaseError.Create(Kind, PcExplain(Kind) + ': ' + Text, Code, Text, ASQL, State);
end;

{ TPcPostgreSQLDriver }

function TPcPostgreSQLDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TPcNativePostgreSQL.Create(AOwner);
end;

function TPcPostgreSQLDriver.LibraryNames: TStringArray;
begin
  Result := TStringArray.Create({$IFDEF WINDOWS}'libpq.dll'{$ELSE}'libpq.so.5'{$ENDIF});
end;

function TPcPostgreSQLDriver.ProductName: String;
begin
  Result := 'PostgreSQL';
end;

function TPcPostgreSQLDriver.LoadedLibrary: String;
begin
  Result := Postgres3LoadedLibrary;
end;

procedure TPcPostgreSQLDriver.LoadLibrary(const AFile: String);
begin
  InitialisePostgres3(AFile);
end;

procedure TPcPostgreSQLDriver.Prepare(ANative: TSQLConnection; const ASettings: TPcSettings);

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

procedure TPcPostgreSQLDriver.Release(ANative: TSQLConnection; ACursor: TSQLCursor);
begin
  TPcNativePostgreSQL(ANative).Release(ACursor);
end;

function TPcPostgreSQLDriver.KindOf(ACode: Integer; const AState: String): TPcErrorKind;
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

{ TPcFirebirdDriver }

function TPcFirebirdDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TPcNativeFirebird.Create(AOwner);
end;

function TPcFirebirdDriver.LibraryNames: TStringArray;
begin
  Result := TStringArray.Create({$IFDEF WINDOWS}'fbclient.dll'{$ELSE}'libfbclient.so.2'{$ENDIF});
end;

function TPcFirebirdDriver.ProductName: String;
begin
  Result := 'Firebird';
end;

function TPcFirebirdDriver.LoadedLibrary: String;
begin
  Result := IBaseLoadedLibrary;
end;

procedure TPcFirebirdDriver.LoadLibrary(const AFile: String);
begin
  InitialiseIBase60(AFile);
end;

procedure TPcFirebirdDriver.Prepare(ANative: TSQLConnection; const ASettings: TPcSettings);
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

procedure TPcFirebirdDriver.PrepareTransaction(ATransaction: TSQLTransaction);
begin
  ATransaction.Params.Clear;
  // O padrão dele não mostra o que os outros confirmaram depois de a transação começar
  ATransaction.Params.Add('isc_tpb_read_committed');
  ATransaction.Params.Add('isc_tpb_rec_version');
  ATransaction.Params.Add('isc_tpb_wait');
  ATransaction.Params.Add('isc_tpb_lock_timeout=' + IntToStr(FOptions.LockTimeout));
end;

function TPcFirebirdDriver.LockClause: String;
begin
  Result := ' with lock';
end;

function TPcFirebirdDriver.PingSQL: String;
begin
  Result := 'select 1 from rdb$database';
end;

function TPcFirebirdDriver.KindOf(ACode: Integer; const AState: String): TPcErrorKind;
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

{ TPcMySQLDriver }

function TPcMySQLDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TMySQL57Connection.Create(AOwner);
  // A DLL do MariaDB diz uma versão só dela, que o conector não conhece
  TMySQL57Connection(Result).SkipLibraryVersionCheck := True;
end;

function TPcMySQLDriver.LibraryNames: TStringArray;
begin
  Result := {$IFDEF WINDOWS}TStringArray.Create('libmariadb.dll', 'libmysql.dll')
    {$ELSE}TStringArray.Create('libmariadb.so.3', 'libmysqlclient.so.21'){$ENDIF};
end;

function TPcMySQLDriver.ProductName: String;
begin
  Result := 'MariaDB';
end;

function TPcMySQLDriver.LoadedLibrary: String;
begin
  Result := MysqlLoadedLibrary;
end;

procedure TPcMySQLDriver.LoadLibrary(const AFile: String);
begin
  InitialiseMysql(AFile);
end;

procedure TPcMySQLDriver.Prepare(ANative: TSQLConnection; const ASettings: TPcSettings);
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

function TPcMySQLDriver.BackslashEscapes: Boolean;
begin
  Result := True;
end;

function TPcMySQLDriver.OpenSQL: String;
begin
  Result := 'set session innodb_lock_wait_timeout = ' + IntToStr(FOptions.LockTimeout);
end;

function TPcMySQLDriver.KindOf(ACode: Integer; const AState: String): TPcErrorKind;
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
