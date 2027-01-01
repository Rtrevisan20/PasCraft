unit CraftDAC.Script;

{$mode objfpc}{$H+}

{
  TCDScript: executa os vários comandos de um arquivo .sql, em ordem.

  Com UseTransaction é tudo ou nada: se um comando falhar, os anteriores são desfeitos. Há exceções,
  que são regras dos bancos:
  - o MySQL confirma sozinho cada CREATE, ALTER e DROP, e o que veio antes dele;
  - no Firebird, uma tabela nova só pode ser usada depois de confirmada, então cada CREATE, ALTER e
    DROP é confirmado na hora, como faz o isql;
  - um COMMIT escrito no script confirma tudo até ali.

  Se já houver uma transação aberta na conexão, o script roda dentro dela e quem abriu é que confirma.
}

interface

uses
  Classes, SysUtils, CraftDAC.Driver, CraftDAC.DB;

type
  /// <summary>Chamado antes de cada comando.</summary>
  /// <param name="ACommand">o comando e a linha dele</param>
  /// <param name="AIndex">qual comando é, a partir de 1</param>
  /// <param name="ACount">quantos são</param>
  TCDScriptProgressEvent = procedure(Sender: TObject; const ACommand: TCDCommand;
    AIndex, ACount: Integer) of object;
  /// <summary>Chamado quando um comando falha.</summary>
  /// <param name="ACommand">o comando e a linha dele</param>
  /// <param name="AContinue">começa falso: o script para, e o erro segue para quem chamou Execute.
  /// Verdadeiro passa para o próximo</param>
  TCDScriptErrorEvent = procedure(Sender: TObject; const ACommand: TCDCommand;
    AError: ECDDatabaseError; var AContinue: Boolean) of object;

  { TCDScript }

  /// <summary>Executa os vários comandos de um arquivo .sql, em ordem. Com UseTransaction é tudo ou
  /// nada, menos onde o banco confirma sozinho: CREATE, ALTER e DROP no MySQL e no
  /// Firebird.</summary>
  TCDScript = class(TComponent)
  private
    FConnection: TCDConnection;
    FErrorLine: Integer;
    // A transação é deste script
    FOwned: Boolean;
    FOnError: TCDScriptErrorEvent;
    FOnProgress: TCDScriptProgressEvent;
    FSQL: TStrings;
    FUseTransaction: Boolean;
    procedure Check(const ACommands: TCDCommands);
    procedure Finish(ACommit: Boolean);
    function Ignored(const ACommand: TCDCommand): Boolean;
    procedure Run(const ACommand: TCDCommand);
    procedure SetConnection(AValue: TCDConnection);
    procedure SetSQL(AValue: TStrings);
  protected
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    /// <summary>Lê o script de um arquivo para SQL. Aceita UTF-8, UTF-16 e o ANSI do
    /// Windows.</summary>
    procedure LoadFromFile(const AFileName: String);
    /// <summary>Executa todos os comandos de SQL. Abre a conexão, se preciso. Se já houver uma
    /// transação aberta, roda dentro dela, e quem abriu é que confirma.</summary>
    /// <returns>quantos comandos deram certo</returns>
    function Execute: Integer;
    /// <summary>A linha do comando que falhou por último, ou 0.</summary>
    property ErrorLine: Integer read FErrorLine;
  published
    /// <summary>A conexão onde o script é executado.</summary>
    property Connection: TCDConnection read FConnection write SetConnection;
    /// <summary>Os comandos, separados por ponto e vírgula. O corpo de um gatilho ou procedimento
    /// fica inteiro, e vale trocar o fim de comando com DELIMITER, do MySQL, ou SET TERM, do
    /// Firebird.</summary>
    property SQL: TStrings read FSQL write SetSQL;
    /// <summary>Executa tudo em uma transação: se um comando falhar, os anteriores são desfeitos. O
    /// MySQL e o Firebird confirmam na hora cada CREATE, ALTER e DROP.</summary>
    property UseTransaction: Boolean read FUseTransaction write FUseTransaction default True;
    /// <summary>Chamado quando um comando falha, para escolher se o script continua. Sem ele, o
    /// script para.</summary>
    property OnError: TCDScriptErrorEvent read FOnError write FOnError;
    /// <summary>Chamado antes de cada comando, para mostrar o andamento.</summary>
    property OnProgress: TCDScriptProgressEvent read FOnProgress write FOnProgress;
  end;

implementation

function IsBegin(const ASQL: String): Boolean;
begin
  Result := CDStartsWith(ASQL, ['BEGIN', 'START TRANSACTION']);
end;

function IsCommit(const ASQL: String): Boolean;
begin
  Result := CDStartsWith(ASQL, ['COMMIT', 'END']);
end;

function IsRollback(const ASQL: String): Boolean;
begin
  Result := CDStartsWith(ASQL, ['ROLLBACK'])
    and not CDStartsWith(ASQL, ['ROLLBACK TO', 'ROLLBACK WORK TO', 'ROLLBACK TRANSACTION TO']);
end;

{ TCDScript }

constructor TCDScript.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FSQL := TStringList.Create;
  FUseTransaction := True;
end;

destructor TCDScript.Destroy;
begin
  SetConnection(nil);
  FSQL.Free;
  inherited Destroy;
end;

procedure TCDScript.SetConnection(AValue: TCDConnection);
begin
  if AValue = FConnection then
    Exit;
  if FConnection <> nil then
    FConnection.RemoveFreeNotification(Self);
  FConnection := AValue;
  if FConnection <> nil then
    FConnection.FreeNotification(Self);
end;

procedure TCDScript.SetSQL(AValue: TStrings);
begin
  FSQL.Assign(AValue);
end;

procedure TCDScript.Notification(AComponent: TComponent; Operation: TOperation);
begin
  inherited Notification(AComponent, Operation);
  if (Operation = opRemove) and (AComponent = FConnection) then
    FConnection := nil;
end;

procedure TCDScript.LoadFromFile(const AFileName: String);
var
  Stream: TFileStream;
  Text: RawByteString;
  Wide: UnicodeString;
begin
  Text := '';
  Wide := '';
  Stream := TFileStream.Create(AFileName, fmOpenRead or fmShareDenyWrite);
  try
    SetLength(Text, Stream.Size);
    if Text <> '' then
      Stream.ReadBuffer(Text[1], Length(Text));
  finally
    Stream.Free;
  end;
  if Copy(Text, 1, 2) = #$FF#$FE then
  begin
    SetLength(Wide, (Length(Text) - 2) div 2);
    if Wide <> '' then
      Move(Text[3], Wide[1], Length(Wide) * 2);
    Text := UTF8Encode(Wide);
  end
  else if Copy(Text, 1, 3) = #$EF#$BB#$BF then
    Delete(Text, 1, 3)
  else if (Text <> '') and (UTF8Decode(Text) <> '') and (UTF8Encode(UTF8Decode(Text)) <> Text) then
  begin
    SetCodePage(Text, 1252, False);
    SetCodePage(Text, CP_UTF8, True);
  end;
  // Os textos do programa são UTF-8: só a etiqueta muda
  SetCodePage(Text, DefaultSystemCodePage, False);
  FSQL.Text := Text;
end;

// O que só tem sentido para o programa de linha de comando do banco
function TCDScript.Ignored(const ACommand: TCDCommand): Boolean;
begin
  case FConnection.Database of
    dkPostgreSQL:
      Result := CDStartsWith(ACommand.SQL, ['\RESTRICT', '\UNRESTRICT']);
    dkFirebird:
      Result := CDStartsWith(ACommand.SQL, ['SET SQL DIALECT', 'SET AUTODDL', 'SET NAMES']);
  else
    Result := False;
  end;
end;

// Antes de executar qualquer coisa, para não parar no meio pelo que já dava para saber
procedure TCDScript.Check(const ACommands: TCDCommands);

  procedure Refuse(const ACommand: TCDCommand; AKind: TCDErrorKind; const AText: String);
  begin
    FErrorLine := ACommand.Line;
    raise ECDDatabaseError.Create(AKind, Format('Linha %d: %s', [ACommand.Line, AText]), 0, '',
      ACommand.SQL);
  end;

var
  Command: TCDCommand;
begin
  for Command in ACommands do
    if Ignored(Command) then
      Continue
    else if Command.SQL[1] = '\' then
      Refuse(Command, ekSQL, 'este comando é do psql, e não do banco: ' + Command.SQL)
    else if (FConnection.Database = dkPostgreSQL) and CDStartsWith(Command.SQL, ['COPY'])
      and (Pos('FROM STDIN', UpperCase(Command.SQL)) > 0) then
      Refuse(Command, ekSQL, 'os dados do COPY só o psql lê. Gere o arquivo com pg_dump --inserts')
    else if FConnection.InTransaction
      and (IsBegin(Command.SQL) or IsCommit(Command.SQL) or IsRollback(Command.SQL)) then
      Refuse(Command, ekTransaction, 'o script controla a transação, mas já há uma aberta na '
        + 'conexão. Confirme ou desfaça antes de executar');
end;

procedure TCDScript.Finish(ACommit: Boolean);
begin
  if not FOwned then
    Exit;
  if ACommit then
    FConnection.Commit
  else
    FConnection.Rollback;
  FOwned := False;
end;

procedure TCDScript.Run(const ACommand: TCDCommand);
var
  Structure, Guarded: Boolean;
begin
  if Ignored(ACommand) then
    Exit;
  if IsCommit(ACommand.SQL) then
    Finish(True)
  else if IsRollback(ACommand.SQL) then
    Finish(False)
  else if IsBegin(ACommand.SQL) then
  begin
    if not FOwned then
      FConnection.StartTransaction;
    FOwned := True;
  end
  else
  begin
    // O SQLite só obedece a estes fora da transação: ela começa no primeiro comando de verdade
    if FUseTransaction and not FOwned and not ((FConnection.Database = dkSQLite)
      and CDStartsWith(ACommand.SQL, ['PRAGMA', 'VACUUM', 'ATTACH', 'DETACH'])) then
    begin
      FConnection.StartTransaction;
      FOwned := True;
    end;
    // Depois de um erro, o PostgreSQL recusa o resto da transação. O ponto de retorno evita isso
    Guarded := Assigned(FOnError) and (FConnection.Database = dkPostgreSQL)
      and FConnection.InTransaction;
    if Guarded then
      FConnection.StartTransaction;
    try
      FConnection.Execute(ACommand.SQL);
    except
      if Guarded then
        FConnection.Rollback;
      raise;
    end;
    if Guarded then
      FConnection.Commit;
    Structure := (FConnection.Database = dkFirebird)
      and CDStartsWith(ACommand.SQL, ['CREATE', 'ALTER', 'DROP', 'RECREATE']);
    if Structure and FOwned and (FConnection.TransactionLevel = 1) then
      Finish(True);
  end;
end;

function TCDScript.Execute: Integer;
var
  Commands: TCDCommands;
  I: Integer;
  Continues, Pragma: Boolean;
begin
  Result := 0;
  FErrorLine := 0;
  FOwned := False;
  Pragma := False;
  if FConnection = nil then
    raise ECDDatabaseError.Create(ekOption, 'Informe a conexão em Connection');
  Commands := CDSplitScript(FSQL.Text, FConnection.Database = dkMySQL);
  if Commands = nil then
    raise ECDDatabaseError.Create(ekOption, 'O SQL está vazio');
  FConnection.Open;
  Check(Commands);
  try
    try
      for I := 0 to High(Commands) do
      begin
        if Assigned(FOnProgress) then
          FOnProgress(Self, Commands[I], I + 1, Length(Commands));
        Pragma := Pragma or CDStartsWith(Commands[I].SQL, ['PRAGMA']);
        try
          Run(Commands[I]);
          Inc(Result);
        except
          on E: ECDDatabaseError do
          begin
            FErrorLine := Commands[I].Line;
            E.Message := Format('Linha %d: %s', [FErrorLine, E.Message]);
            Continues := False;
            if Assigned(FOnError) then
              FOnError(Self, Commands[I], E, Continues);
            if not Continues then
              raise;
          end;
        end;
      end;
      if FOwned and not FUseTransaction then
        raise ECDDatabaseError.Create(ekTransaction,
          'O script abriu uma transação e não confirmou. O que ela fez foi desfeito');
      Finish(True);
    except
      // O erro que importa é o primeiro: a conexão pode ter caído
      try
        Finish(False);
      except
        on ECDDatabaseError do
          FOwned := False;
      end;
      raise;
    end;
  finally
    // Um script pode ter mudado isto, e a conexão continua em uso
    if Pragma and (FConnection.Database = dkSQLite) and FConnection.Connected
      and not FConnection.InTransaction then
      FConnection.Execute('PRAGMA foreign_keys=' + IntToStr(Ord(FConnection.SQLite.ForeignKeys)));
  end;
end;

end.
