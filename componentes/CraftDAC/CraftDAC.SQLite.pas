unit CraftDAC.SQLite;

{$mode objfpc}{$H+}

{ Model: o driver do SQLite e as opções que só ele tem. }

interface

uses
  Classes, SysUtils, DB, sqldb, sqlite3conn, sqlite3dyn, CraftDAC.Driver, CraftDAC.Trace;

type
  /// <summary>O jeito como o SQLite guarda o que ainda não foi confirmado. sjKeep deixa como o
  /// arquivo já está.</summary>
  TCDSQLiteJournal = (sjKeep, sjDelete, sjWAL);

  { TCDSQLiteOptions }

  /// <summary>As opções que só o SQLite tem.</summary>
  TCDSQLiteOptions = class(TPersistent)
  private
    FBusyTimeout: Integer;
    FCreateIfMissing, FForeignKeys, FReadOnly: Boolean;
    FJournal: TCDSQLiteJournal;
    FLibraryFile: String;
  public
    constructor Create;
    procedure Assign(Source: TPersistent); override;
  published
    /// <summary>Quanto esperar, em milésimos de segundo, quando outro programa está
    /// gravando.</summary>
    property BusyTimeout: Integer read FBusyTimeout write FBusyTimeout default 5000;
    /// <summary>Cria o arquivo do banco, se ele não existir. Desligado, um caminho digitado errado
    /// dá erro em vez de criar um banco vazio.</summary>
    property CreateIfMissing: Boolean read FCreateIfMissing write FCreateIfMissing default False;
    /// <summary>Confere as chaves estrangeiras. O SQLite, sozinho, não confere.</summary>
    property ForeignKeys: Boolean read FForeignKeys write FForeignKeys default True;
    /// <summary>Como o SQLite guarda o que ainda não foi confirmado. sjKeep deixa como o arquivo já
    /// está.</summary>
    property Journal: TCDSQLiteJournal read FJournal write FJournal default sjKeep;
    /// <summary>Onde está a DLL do SQLite. Vazio procura ao lado do programa, no Windows e no
    /// PATH.</summary>
    property LibraryFile: String read FLibraryFile write FLibraryFile;
    /// <summary>Abre o banco só para leitura.</summary>
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
  end;

  { TCDSQLiteDriver }

  TCDSQLiteDriver = class(TCDDriver)
  private
    FOptions: TCDSQLiteOptions;
    procedure Check(ANative: TSQLConnection; const ASQL: String);
    procedure FindLibrary;
  public
    constructor Create(AOptions: TCDSQLiteOptions);
    function CreateNative(AOwner: TComponent): TSQLConnection; override;
    procedure Prepare(ANative: TSQLConnection; const ASettings: TCDSettings); override;
    procedure Opened(ANative: TSQLConnection); override;
    function RunOutside(ANative: TSQLConnection; const ASQL: String): Boolean; override;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): ECDDatabaseError;
      override;
  end;

implementation

function KindOf(ACode: Integer): TCDErrorKind;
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

function Explain(AKind: TCDErrorKind; ACode: Integer): String;
begin
  if AKind <> ekConnection then
    Result := CDExplain(AKind)
  else if ACode and 255 = 14 then
    Result := 'Não foi possível abrir o banco'
  else
    Result := 'O arquivo não é um banco SQLite, ou está danificado';
end;

{ TCDSQLiteOptions }

constructor TCDSQLiteOptions.Create;
begin
  inherited Create;
  FBusyTimeout := 5000;
  FForeignKeys := True;
end;

procedure TCDSQLiteOptions.Assign(Source: TPersistent);
var
  Other: TCDSQLiteOptions;
begin
  if Source is TCDSQLiteOptions then
  begin
    Other := TCDSQLiteOptions(Source);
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

{ TCDSQLiteDriver }

constructor TCDSQLiteDriver.Create(AOptions: TCDSQLiteOptions);
begin
  inherited Create;
  FOptions := AOptions;
end;

type
  { TCDTracedSQLite }

  TCDTracedSQLite = class(TSQLite3Connection)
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

constructor TCDTracedSQLite.Create(AOwner: TComponent; ATrace: TCDTrace);
begin
  FTrace := ATrace;
  inherited Create(AOwner);
end;

{$macro on}
{$define CDTraced := TCDTracedSQLite}
{$I CraftDAC.Trace.inc}

function TCDSQLiteDriver.CreateNative(AOwner: TComponent): TSQLConnection;
begin
  Result := TCDTracedSQLite.Create(AOwner, Trace);
end;

procedure TCDSQLiteDriver.FindLibrary;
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
      raise ECDDatabaseError.Create(ekLibrary, 'O programa já está usando outra DLL do SQLite: '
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
    {$IFDEF UNIX}
    // O nome sem número só existe onde há o pacote de desenvolvimento
    if Works('libsqlite3.so.0') then
      Exit;
    {$ENDIF}
  end;
  raise ECDDatabaseError.Create(ekLibrary, 'Não achei uma DLL do SQLite de '
    + {$IFDEF CPU64}'64'{$ELSE}'32'{$ENDIF} + ' bits. Procurei em:' + Tried);
end;

{ O arquivo do banco. No Linux, um caminho escrito no Windows também vale: a barra vira a de lá e, no WSL,
  o disco D: é a pasta /mnt/d. }
function DatabaseFile(const AName: String): String;
{$IFDEF UNIX}
var
  Drive: String;
{$ENDIF}
begin
  Result := AName;
  {$IFDEF UNIX}
  // Uma barra invertida também pode fazer parte do nome de um arquivo do Linux
  if FileExists(AName) then
    Exit;
  Result := StringReplace(AName, '\', '/', [rfReplaceAll]);
  if (Length(Result) > 2) and (Result[1] in ['A'..'Z', 'a'..'z']) and (Result[2] = ':') and (Result[3] = '/') then
  begin
    Drive := '/mnt/' + LowerCase(Result[1]);
    if DirectoryExists(Drive) then
      Result := Drive + Copy(Result, 3, MaxInt)
    else
      Result := AName;
  end;
  {$ENDIF}
end;

procedure TCDSQLiteDriver.Prepare(ANative: TSQLConnection; const ASettings: TCDSettings);
const
  Journals: array[TCDSQLiteJournal] of String = ('', 'DELETE', 'WAL');
var
  Native: TSQLite3Connection;
  FileName: String;
  Name: RawByteString;
begin
  Native := TSQLite3Connection(ANative);
  FileName := DatabaseFile(ASettings.DatabaseName);
  if Trim(ASettings.DatabaseName) = '' then
    raise ECDDatabaseError.Create(ekOption,
      'Informe o arquivo do banco em DatabaseName, ou ":memory:" para um banco só na memória');
  if FOptions.BusyTimeout < 0 then
    raise ECDDatabaseError.Create(ekOption, 'BusyTimeout não pode ser negativo');
  if FOptions.ReadOnly and FOptions.CreateIfMissing then
    raise ECDDatabaseError.Create(ekOption, 'ReadOnly e CreateIfMissing não podem ser usados juntos');
  if (ASettings.DatabaseName <> ':memory:') and not FOptions.CreateIfMissing
    and not FileExists(FileName) then
    raise ECDDatabaseError.Create(ekConnection, 'O arquivo do banco não existe: '
      + {$IFDEF UNIX}FileName{$ELSE}ExpandFileName(FileName){$ENDIF}
      + '. Para criar um banco novo, ligue SQLite.CreateIfMissing');
  FindLibrary;

  // O SQLite espera o caminho em UTF-8, seja qual for a página de código do programa
  Name := UTF8Encode(UnicodeString(FileName));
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

procedure TCDSQLiteDriver.Check(ANative: TSQLConnection; const ASQL: String);
begin
  if sqlite3_exec(ANative.Handle, PChar(ASQL), nil, nil, nil) <> SQLITE_OK then
    raise Translate(ANative, nil, ASQL);
end;

procedure TCDSQLiteDriver.Opened(ANative: TSQLConnection);
begin
  sqlite3_busy_timeout(ANative.Handle, FOptions.BusyTimeout);
  // O SQLite só lê o arquivo no primeiro comando. Assim um arquivo errado falha já ao abrir
  Check(ANative, 'PRAGMA schema_version');
end;

function TCDSQLiteDriver.RunOutside(ANative: TSQLConnection; const ASQL: String): Boolean;
begin
  // Dentro de uma transação, o VACUUM falha e a troca de foreign_keys não faz nada
  Result := CDStartsWith(ASQL, ['PRAGMA', 'VACUUM', 'ATTACH', 'DETACH']);
  if Result then
    Check(ANative, ASQL);
end;

function TCDSQLiteDriver.Translate(ANative: TSQLConnection; E: Exception;
  const ASQL: String): ECDDatabaseError;
var
  Code: Integer;
  Text: String;
  Kind: TCDErrorKind;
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
    Exit(ECDDatabaseError.Create(ekUnknown, Text, 0, Text, ASQL));
  Kind := KindOf(Code);
  Result := ECDDatabaseError.Create(Kind, Explain(Kind, Code) + ': ' + Text, Code, Text, ASQL);
end;

end.
