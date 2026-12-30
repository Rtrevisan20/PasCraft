unit PasCraftDBSQLite;

{$mode objfpc}{$H+}

{ Model: o driver do SQLite e as opções que só ele tem. }

interface

uses
  Classes, SysUtils, DB, sqldb, sqlite3conn, sqlite3dyn, PasCraftDBDriver;

type
  // O jeito como o SQLite guarda o que ainda não foi confirmado
  TPcSQLiteJournal = (sjKeep, sjDelete, sjWAL);

  { TPcSQLiteOptions }

  TPcSQLiteOptions = class(TPersistent)
  private
    FBusyTimeout: Integer;
    FCreateIfMissing, FForeignKeys, FReadOnly: Boolean;
    FJournal: TPcSQLiteJournal;
    FLibraryFile: String;
  public
    constructor Create;
    procedure Assign(Source: TPersistent); override;
  published
    // Quanto esperar, em milissegundos, quando outro programa está gravando
    property BusyTimeout: Integer read FBusyTimeout write FBusyTimeout default 5000;
    // Desligado, um caminho digitado errado dá erro em vez de criar um banco vazio
    property CreateIfMissing: Boolean read FCreateIfMissing write FCreateIfMissing default False;
    property ForeignKeys: Boolean read FForeignKeys write FForeignKeys default True;
    // sjKeep deixa como o arquivo já está
    property Journal: TPcSQLiteJournal read FJournal write FJournal default sjKeep;
    // Vazio procura ao lado do programa, no Windows e no PATH
    property LibraryFile: String read FLibraryFile write FLibraryFile;
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
  end;

  { TPcSQLiteDriver }

  TPcSQLiteDriver = class(TPcDriver)
  private
    FOptions: TPcSQLiteOptions;
    procedure Check(ANative: TSQLConnection; const ASQL: String);
    procedure FindLibrary;
  public
    constructor Create(AOptions: TPcSQLiteOptions);
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TPcSettings); override;
    procedure Opened(ANative: TSQLConnection); override;
    procedure Ping(ANative: TSQLConnection); override;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): EPcDatabaseError;
      override;
  end;

implementation

function KindOf(ACode: Integer): TPcErrorKind;
begin
  case ACode of
    787: Exit(ekForeignKey);
    1299: Exit(ekRequired);
    1555, 2067, 2579: Exit(ekUniqueKey);
    275: Exit(ekCheck);
  end;
  // Os 8 bits de baixo são o erro geral; o resto é o detalhe
  case ACode and 255 of
    1: Result := ekSQL;
    5, 6: Result := ekBusy;
    8: Result := ekReadOnly;
    11, 14, 26: Result := ekConnection;
  else
    Result := ekUnknown;
  end;
end;

function Explain(AKind: TPcErrorKind; ACode: Integer): String;
begin
  case AKind of
    ekUniqueKey: Result := 'Já existe um registro com esse valor';
    ekForeignKey: Result := 'O registro depende de outro que não existe, ou outro depende dele';
    ekRequired: Result := 'Falta preencher um campo obrigatório';
    ekCheck: Result := 'O valor não passou em uma regra da tabela';
    ekBusy: Result := 'O banco está em uso por outro programa';
    ekReadOnly: Result := 'O banco está aberto só para leitura';
    ekSQL: Result := 'O banco não aceitou o comando';
    ekConnection:
      if ACode and 255 = 14 then
        Result := 'Não foi possível abrir o banco'
      else
        Result := 'O arquivo não é um banco SQLite, ou está danificado';
  else
    Result := 'Erro no banco';
  end;
end;

{ TPcSQLiteOptions }

constructor TPcSQLiteOptions.Create;
begin
  inherited Create;
  FBusyTimeout := 5000;
  FForeignKeys := True;
end;

procedure TPcSQLiteOptions.Assign(Source: TPersistent);
var
  Other: TPcSQLiteOptions;
begin
  if Source is TPcSQLiteOptions then
  begin
    Other := TPcSQLiteOptions(Source);
    FBusyTimeout := Other.FBusyTimeout;
    FCreateIfMissing := Other.FCreateIfMissing;
    FForeignKeys := Other.FForeignKeys;
    FJournal := Other.FJournal;
    FLibraryFile := Other.FLibraryFile;
    FReadOnly := Other.FReadOnly;
  end
  else
    inherited Assign(Source);
end;

{ TPcSQLiteDriver }

constructor TPcSQLiteDriver.Create(AOptions: TPcSQLiteOptions);
begin
  inherited Create;
  FOptions := AOptions;
end;

function TPcSQLiteDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TSQLite3Connection.Create(AOwner);
end;

procedure TPcSQLiteDriver.FindLibrary;
var
  Tried: String;

  function Works(const AFile: String): Boolean;
  begin
    Tried := Tried + LineEnding + '  ' + AFile;
    Result := TryInitializeSqlite(UnicodeString(AFile)) > 0;
    if Result then
    begin
      // O conector carrega de novo por este nome, e solta a sua parte ao fechar
      SQLiteDefaultLibrary := AFile;
      ReleaseSqlite;
    end;
  end;

begin
  // A DLL é uma só para o programa inteiro: vale a primeira que abriu
  if SQLiteLoadedLibrary <> '' then
  begin
    if (FOptions.LibraryFile <> '')
      and not SameText(FOptions.LibraryFile, String(SQLiteLoadedLibrary)) then
      raise EPcDatabaseError.Create(ekLibrary, 'O programa já está usando outra DLL do SQLite: '
        + String(SQLiteLoadedLibrary));
    Exit;
  end;
  Tried := '';
  if FOptions.LibraryFile <> '' then
  begin
    if Works(FOptions.LibraryFile) then
      Exit;
  end
  else
  begin
    if Works(ExtractFilePath(ParamStr(0)) + 'sqlite3.dll') then
      Exit;
    {$IFDEF WIN64}
    // Vem com o Windows 10 e 11. Em 32 bits ela é chamada de outro jeito, e não serve
    if Works(IncludeTrailingPathDelimiter(GetEnvironmentVariable('SystemRoot'))
      + 'System32\winsqlite3.dll') then
      Exit;
    {$ENDIF}
    if Works(Sqlite3Lib) then
      Exit;
  end;
  raise EPcDatabaseError.Create(ekLibrary, 'Não achei uma DLL do SQLite de '
    + {$IFDEF CPU64}'64'{$ELSE}'32'{$ENDIF} + ' bits. Procurei em:' + Tried);
end;

procedure TPcSQLiteDriver.Prepare(ANative: TSQLConnection; const ASettings: TPcSettings);
const
  Journals: array[TPcSQLiteJournal] of String = ('', 'DELETE', 'WAL');
var
  Native: TSQLite3Connection;
  Name: RawByteString;
begin
  Native := TSQLite3Connection(ANative);
  if Trim(ASettings.DatabaseName) = '' then
    raise EPcDatabaseError.Create(ekOption,
      'Informe o arquivo do banco em DatabaseName, ou ":memory:" para um banco só na memória');
  if FOptions.BusyTimeout < 0 then
    raise EPcDatabaseError.Create(ekOption, 'BusyTimeout não pode ser negativo');
  if FOptions.ReadOnly and FOptions.CreateIfMissing then
    raise EPcDatabaseError.Create(ekOption, 'ReadOnly e CreateIfMissing não podem ser usados juntos');
  if (ASettings.DatabaseName <> ':memory:') and not FOptions.CreateIfMissing
    and not FileExists(ASettings.DatabaseName) then
    raise EPcDatabaseError.Create(ekConnection, 'O arquivo do banco não existe: '
      + ExpandFileName(ASettings.DatabaseName)
      + '. Para criar um banco novo, ligue SQLite.CreateIfMissing');
  FindLibrary;

  // O SQLite espera o caminho em UTF-8, seja qual for a página de código do programa
  Name := UTF8Encode(UnicodeString(ASettings.DatabaseName));
  SetCodePage(Name, DefaultSystemCodePage, False);
  Native.DatabaseName := Name;
  Native.CharSet := 'UTF8';
  if FOptions.ReadOnly then
    Native.OpenFlags := [sofReadOnly]
  else if FOptions.CreateIfMissing or (ASettings.DatabaseName = ':memory:') then
    Native.OpenFlags := [sofReadWrite, sofCreate]
  else
    Native.OpenFlags := [sofReadWrite];
  Native.Params.Clear;
  if FOptions.ForeignKeys then
    Native.Params.Add('foreign_keys=1')
  else
    Native.Params.Add('foreign_keys=0');
  if FOptions.Journal <> sjKeep then
    Native.Params.Add('journal_mode=' + Journals[FOptions.Journal]);
end;

procedure TPcSQLiteDriver.Check(ANative: TSQLConnection; const ASQL: String);
begin
  if sqlite3_exec(ANative.Handle, PChar(ASQL), nil, nil, nil) <> SQLITE_OK then
    raise Translate(ANative, nil, ASQL);
end;

procedure TPcSQLiteDriver.Opened(ANative: TSQLConnection);
begin
  sqlite3_busy_timeout(ANative.Handle, FOptions.BusyTimeout);
  // O SQLite só lê o arquivo no primeiro comando. Assim um arquivo errado falha já ao abrir
  Check(ANative, 'PRAGMA schema_version');
end;

procedure TPcSQLiteDriver.Ping(ANative: TSQLConnection);
begin
  Check(ANative, 'PRAGMA schema_version');
end;

function TPcSQLiteDriver.Translate(ANative: TSQLConnection; E: Exception;
  const ASQL: String): EPcDatabaseError;
var
  Code: Integer;
  Text: String;
  Kind: TPcErrorKind;
begin
  Code := 0;
  Text := '';
  if E is ESQLDatabaseError then
  begin
    Code := ESQLDatabaseError(E).ErrorCode;
    Text := E.Message;
  end
  // Os outros erros do SQLdb chegam sem código, mas a conexão ainda se lembra dele
  else if ANative.Connected and (ANative.Handle <> nil) then
  begin
    Code := sqlite3_extended_errcode(ANative.Handle);
    if (Code = SQLITE_OK) or (Code = SQLITE_ROW) or (Code = SQLITE_DONE) then
      Code := 0
    else
      Text := StrPas(sqlite3_errmsg(ANative.Handle));
  end;
  if (Text = '') and (E <> nil) then
    Text := E.Message;
  if Code = 0 then
    Exit(EPcDatabaseError.Create(ekUnknown, Text, 0, Text, ASQL));
  Kind := KindOf(Code);
  Result := EPcDatabaseError.Create(Kind, Explain(Kind, Code) + ': ' + Text, Code, Text, ASQL);
end;

end.
