unit CraftDAC.DB;

{$mode objfpc}{$H+}

{
  Os componentes de banco de dados: TCDConnection e TCDQuery.

  Fora de uma transação, cada comando é confirmado na hora. Entre StartTransaction e Commit nada é
  confirmado, e uma transação dentro da outra vira um ponto de retorno.

  O que se muda em uma consulta vai para o banco a cada Post ou, com CachedUpdates, só em
  ApplyUpdates. Das duas formas é tudo ou nada: se um registro falhar, nenhum é gravado e todos
  continuam pendentes.

  Uma conexão e as suas consultas são usadas por uma thread de cada vez.
}

interface

uses
  Classes, SysUtils, Variants, DB, BufDataset, sqldb, CraftDAC.Driver, CraftDAC.Trace, CraftDAC.Changes, CraftDAC.SQLite,
  CraftDAC.Servers;

type
  /// <summary>O banco de uma conexão. dkMySQL serve também para o MariaDB.</summary>
  TCDDatabaseKind = (dkSQLite, dkPostgreSQL, dkFirebird, dkMySQL);

  TCDConnection = class;
  /// <summary>Recebe o texto de cada comando que a conexão manda para o banco.</summary>
  TCDLogEvent = procedure(Sender: TObject; const ASQL: String) of object;

  /// <summary>O que fazer quando outra pessoa mudou o mesmo registro. caStop não grava nada e gera
  /// ECDConflictError. caKeepMine grava por cima. caKeepTheirs desiste da minha mudança e fica com
  /// o que está no banco.</summary>
  TCDConflictAction = (caStop, caKeepMine, caKeepTheirs);
  /// <summary>Chamado ao gravar um registro que outra pessoa mudou. AConflict diz quais campos, e
  /// AAction o que fazer.</summary>
  TCDConflictEvent = procedure(Sender: TObject; AConflict: ECDConflictError;
    var AAction: TCDConflictAction) of object;

  { TCDQuery }

  /// <summary>Uma consulta: o SQL, os registros que ele traz e a gravação do que muda neles. Cada
  /// Post já grava no banco, ou só em ApplyUpdates com CachedUpdates ligado.</summary>
  TCDQuery = class(TSQLQuery, ICDChangeTarget)
  private
    type
      TCDFilledField = record
        Field: TField;
        Value: Variant;
      end;
    var
    FCachedUpdates, FDetectConflicts, FSaved, FWantActive: Boolean;
    FMarkedKey: TStringArray; // os campos do formulário que MarkKey pôs como chave
    {$IF FPC_FULLVERSION < 30204}
    FFailure: Exception;
    {$ENDIF}
    FConnection: TCDConnection;
    // As chaves que o banco deu nesta gravação
    FGenerated: array of Variant;
    // Os campos a gravar mesmo sem eu ter mudado, depois de um conflito
    FOverwrite: TFPList;
    // O que o banco preencheu em cada mudança desta gravação, na ordem delas
    FFilled: array of array of TCDFilledField;
    FFilledAt: Integer;
    FReader: TCDQuery;
    FNoReadBack: Boolean; // quem grava já lê o registro de novo
    FOnConflict: TCDConflictEvent;
    // A chave que o banco preenche sozinho: um só campo, inteiro
    function KeyField: TField;
    // Diz se ainda é preciso gravar
    function CheckConflict(AKind: TUpdateKind): Boolean;
    procedure ForgetGenerated;
    // As consultas que o SQLdb cria para gravar são desta classe, mas não têm Connection
    function IsInternal: Boolean;
    procedure TakeTheirs(ACurrent: TDataSet);
    function OpenRow(ARow: TCDQuery; AOriginal, ALock: Boolean): Boolean;
    procedure ReadBack;
    procedure ShowFilled;
    procedure Bind;
    procedure AskConflict(const ADifferences: TCDFieldConflicts; ADeleted: Boolean; AKind: TUpdateKind;
      out AAction: TCDConflictAction);
    procedure CheckFormFields;
    procedure MarkKey;
    procedure SaveChanges(AChanges: TCDChanges);
    procedure BeginSave;
    procedure EndSave(ASucceeded: Boolean);
    function SaveConnection: TObject;
    procedure Ready;
    procedure SetValues(const AValues: array of Variant);
    procedure SetConnection(AValue: TCDConnection);
  protected
    // Antes de abrir ou executar: a hora de quem escreve o próprio SQL, como o TCDTable
    procedure BuildSQL; virtual;
    // O SQL que veio em Open ou ExecSQL
    procedure ReplaceSQL(const ASQL: String); virtual;
    procedure ApplyRecUpdate(UpdateKind: TUpdateKind); override;
    {$IF FPC_FULLVERSION >= 30204}
    function ApplyRecUpdateEx(UpdateKind: TUpdateKind): TApplyRecUpdateResult; override;
    {$ELSE}
    procedure KeepOldValues(Sender: TObject; DataSet: TCustomBufDataset; E: EUpdateError;
      UpdateKind: TUpdateKind; var Response: TResolverResponse);
    {$ENDIF}
    procedure ChooseActive(AValue: Boolean);
    function GetActive: Boolean;
    function GetMasterSource: TDataSource;
    procedure SaveRecord(UpdateKind: TUpdateKind);
    function SkipUnchanged(out ASkipped: TFPList): Boolean;
    procedure SetMasterSource(AValue: TDataSource);
    procedure DoAfterDelete; override;
    procedure DoAfterOpen; override;
    procedure DoAfterPost; override;
    procedure InternalOpen; override;
    procedure DoAfterRefresh; override;
    procedure DoOnNewRecord; override;
    procedure InternalRefresh; override;
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
    procedure OpenCursor(InfoQuery: Boolean); override;
    procedure SetActive(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    {$IF FPC_FULLVERSION < 30204}
    function CreateBlobStream(Field: TField; Mode: TBlobStreamMode): TStream; override;
    {$ENDIF}
    /// <summary>Abre a consulta com este SQL, que passa a ser o do componente.</summary>
    procedure Open(const ASQL: String); overload;
    /// <summary>Abre a consulta com este SQL e os valores dos parâmetros: Open('select * from x
    /// where a = :a and b &gt; :b', [10, 20]).</summary>
    /// <param name="ASQL">o comando, com os parâmetros depois de dois-pontos</param>
    /// <param name="AValues">os valores, na ordem em que os parâmetros aparecem; um nome repetido
    /// conta uma vez só. Uma data em uma variável TDate chega como número: use TDateTime</param>
    procedure Open(const ASQL: String; const AValues: array of Variant); overload;
    /// <summary>Abre a consulta com o SQL que já está no componente e estes valores para os
    /// parâmetros.</summary>
    /// <param name="AValues">os valores, na ordem em que os parâmetros aparecem no SQL</param>
    procedure Open(const AValues: array of Variant); overload;
    /// <summary>Executa o SQL do componente, quando ele não traz registros: INSERT, UPDATE, DELETE,
    /// CREATE... RowsAffected diz quantos mudaram.</summary>
    procedure ExecSQL; override; overload;
    /// <summary>Executa este comando, que não traz registros.</summary>
    /// <returns>quantos registros mudaram</returns>
    function ExecSQL(const ASQL: String): Integer; overload;
    /// <summary>Executa este comando com os valores dos parâmetros: ExecSQL('delete from x where id
    /// = :id', [10]).</summary>
    /// <param name="AValues">os valores, na ordem em que os parâmetros aparecem; um nome repetido
    /// conta uma vez só</param>
    /// <returns>quantos registros mudaram</returns>
    function ExecSQL(const ASQL: String; const AValues: array of Variant): Integer; overload;
    /// <summary>Executa o SQL que já está no componente com estes valores para os
    /// parâmetros.</summary>
    /// <param name="AValues">os valores, na ordem em que os parâmetros aparecem no SQL</param>
    /// <returns>quantos registros mudaram</returns>
    function ExecSQL(const AValues: array of Variant): Integer; overload;
    /// <summary>Grava tudo o que está pendente, ou nada: se um registro falhar, todos continuam
    /// pendentes. Usado com CachedUpdates ligado.</summary>
    procedure ApplyUpdates(MaxErrors: Integer); override;
  published
    /// <summary>Se a consulta está aberta. No designer a escolha só fica guardada: ela abre com o
    /// programa.</summary>
    property Active: Boolean read GetActive write ChooseActive default False;
    /// <summary>Ligado, as mudanças esperam por ApplyUpdates. Desligado, cada Post e cada Delete já
    /// grava no banco.</summary>
    property CachedUpdates: Boolean read FCachedUpdates write FCachedUpdates default False;
    /// <summary>Ao gravar, confere se outra pessoa mudou o registro depois que ele foi lido.
    /// Desligado, quem grava por último vence, sem aviso.</summary>
    property DetectConflicts: Boolean read FDetectConflicts write FDetectConflicts default True;
    /// <summary>Chamado quando outra pessoa mudou o registro que vai ser gravado, para escolher o
    /// que fazer. Sem ele, a gravação para com ECDConflictError.</summary>
    property OnConflict: TCDConflictEvent read FOnConflict write FOnConflict;
    /// <summary>A conexão onde o SQL é executado.</summary>
    property Connection: TCDConnection read FConnection write SetConnection;
    /// <summary>Só para uma consulta de detalhe: os parâmetros do SQL vêm do registro atual da
    /// principal. Para mostrar esta consulta em uma grade, use DataSet do TDataSource.</summary>
    property MasterSource: TDataSource read GetMasterSource write SetMasterSource;
    /// <summary>O mesmo que MasterSource, com o nome que se confunde com a ligação da grade.
    /// Prefira MasterSource: o designer não mostra este, e o formulário não o guarda.</summary>
    property DataSource stored False;
  end;

  { TCDCommandListener }

  /// <summary>Quem acompanha os comandos de uma conexão, como o TCDMonitor.</summary>
  TCDCommandListener = class(TComponent)
  protected
    procedure CommandDone(const ACommand: TCDMonitorCommand); virtual; abstract;
  end;

  { TCDConnection }

  /// <summary>A conexão com o banco. Fora de uma transação, cada comando é confirmado na hora. É
  /// usada por uma thread de cada vez, com as suas consultas.</summary>
  TCDConnection = class(TComponent)
  private
    FDatabase: TCDDatabaseKind;
    FDriver: TCDDriver;
    FLevel: Integer;
    FListeners: TFPList;
    FNative: TSQLConnection;
    FOnConnectionLost: TNotifyEvent;
    FOnLog: TCDLogEvent;
    FQueries: TFPList;
    FSavePassword: Boolean;
    FServer: TCDServerOptions;
    FSettings: TCDSettings;
    FSQLite: TCDSQLiteOptions;
    FTransaction: TSQLTransaction;
    FWantConnected: Boolean;
    procedure CheckClosed(const AProperty: String);
    procedure CommandDone(const ACommand: TCDMonitorCommand);
    procedure CreateDriver;
    procedure FreeDriver;
    function GetConnected: Boolean;
    procedure NativeLog(Sender: TSQLConnection; EventType: TDBEventType; const Msg: String);
    procedure SetConnected(AValue: Boolean);
    procedure SetDatabase(AValue: TCDDatabaseKind);
    procedure SetDatabaseName(const AValue: String);
    procedure SetHostName(const AValue: String);
    procedure SetOnLog(AValue: TCDLogEvent);
    procedure SetPassword(const AValue: String);
    procedure SetPort(AValue: Integer);
    procedure SetServer(AValue: TCDServerOptions);
    procedure SetSQLite(AValue: TCDSQLiteOptions);
    procedure SetUserName(const AValue: String);
    procedure WatchCommands;
  protected
    procedure Loaded; override;
    // Confirma ou desfaz o que um comando fez fora de uma transação
    procedure EndCommand(ASucceeded: Boolean);
    // Sai sempre por exceção
    procedure Fail(E: Exception; const ASQL: String);
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    /// <summary>Abre a conexão. Se já estiver aberta, não faz nada.</summary>
    procedure Open;
    /// <summary>Fecha a conexão. Uma transação aberta é desfeita, e nunca confirmada
    /// sozinha.</summary>
    procedure Close;
    /// <summary>Pergunta ao banco se ele ainda responde. Não abre a conexão.</summary>
    /// <returns>falso se ela está fechada ou se o servidor não respondeu</returns>
    function Ping: Boolean;
    /// <summary>O nome de uma tabela ou de um campo entre as aspas deste banco. Entre aspas, ele
    /// precisa estar escrito igual ao do banco.</summary>
    function QuoteName(const AName: String): String;
    /// <summary>Põe em AList as tabelas do banco, como ele as escreve. Abre a conexão, se
    /// preciso.</summary>
    procedure GetTableNames(AList: TStrings);
    /// <summary>Põe em AList os campos de uma tabela, como o banco os escreve. Abre a conexão, se
    /// preciso.</summary>
    procedure GetFieldNames(const ATable: String; AList: TStrings);
    /// <summary>Executa um comando que não traz registros, sem precisar de um TCDQuery. Abre a
    /// conexão, se preciso. Aqui não há parâmetros: dois-pontos são só texto.</summary>
    /// <returns>quantos registros mudaram</returns>
    function Execute(const ASQL: String): Integer; overload;
    /// <summary>Executa um comando com os valores dos parâmetros: Execute('delete from x where id =
    /// :id', [10]).</summary>
    /// <param name="AValues">os valores, na ordem em que os parâmetros aparecem; um nome repetido
    /// conta uma vez só</param>
    /// <returns>quantos registros mudaram</returns>
    function Execute(const ASQL: String; const AValues: array of Variant): Integer; overload;
    /// <summary>Começa uma transação: nada é confirmado até o Commit. Dentro de outra, marca um
    /// ponto de retorno. Abre a conexão, se preciso.</summary>
    procedure StartTransaction;
    /// <summary>Confirma a transação. Dentro de outra, só fecha o ponto de retorno: quem confirma é
    /// o Commit de fora. Se falhar, a transação continua aberta. Sem transação, gera um
    /// erro.</summary>
    procedure Commit;
    /// <summary>Desfaz a transação ou, dentro de outra, volta ao ponto de retorno. Sem transação,
    /// gera um erro.</summary>
    procedure Rollback;
    /// <summary>Se há uma transação aberta com StartTransaction.</summary>
    function InTransaction: Boolean;
    /// <summary>Passa a avisar este componente de cada comando. O TCDMonitor faz isso
    /// sozinho.</summary>
    procedure AddListener(AListener: TCDCommandListener);
    /// <summary>Para de avisar este componente.</summary>
    procedure RemoveListener(AListener: TCDCommandListener);
    /// <summary>Quantas transações estão abertas, uma dentro da outra: 0 fora de uma, 1 dentro
    /// dela, 2 ou mais nos pontos de retorno.</summary>
    property TransactionLevel: Integer read FLevel;
  published
    /// <summary>Qual é o banco. Só muda com a conexão fechada.</summary>
    property Database: TCDDatabaseKind read FDatabase write SetDatabase default dkSQLite;
    /// <summary>O nome do banco no servidor ou, no SQLite e no Firebird, o arquivo. Só muda com a
    /// conexão fechada.</summary>
    property DatabaseName: String read FSettings.DatabaseName write SetDatabaseName;
    /// <summary>O endereço do servidor, como localhost ou 192.168.0.10. O SQLite não usa.</summary>
    property HostName: String read FSettings.HostName write SetHostName;
    /// <summary>A porta do servidor. 0 usa a porta padrão do banco.</summary>
    property Port: Integer read FSettings.Port write SetPort default 0;
    /// <summary>O usuário do banco. O SQLite não usa.</summary>
    property UserName: String read FSettings.UserName write SetUserName;
    /// <summary>A senha do banco. Só vai para o formulário com SavePassword ligado, e em texto
    /// aberto.</summary>
    property Password: String read FSettings.Password write SetPassword stored FSavePassword;
    /// <summary>Guarda a senha no formulário, em texto aberto: quem tiver o programa ou o código
    /// consegue ler. Desligado, o programa precisa informar Password antes de abrir.</summary>
    property SavePassword: Boolean read FSavePassword write FSavePassword default False;
    /// <summary>As opções que só o SQLite tem.</summary>
    property SQLite: TCDSQLiteOptions read FSQLite write SetSQLite;
    /// <summary>As opções do PostgreSQL, do Firebird e do MySQL.</summary>
    property Server: TCDServerOptions read FServer write SetServer;
    /// <summary>Se a conexão está aberta. No designer só fica anotado: ela abre com o
    /// programa.</summary>
    property Connected: Boolean read GetConnected write SetConnected default False;
    /// <summary>Chamado quando o servidor para de responder. Feche e abra de novo para voltar a
    /// usar.</summary>
    property OnConnectionLost: TNotifyEvent read FOnConnectionLost write FOnConnectionLost;
    /// <summary>Recebe o texto de cada comando. Para ver também os valores e o tempo, use um
    /// TCDMonitor.</summary>
    property OnLog: TCDLogEvent read FOnLog write SetOnLog;
  end;

implementation

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele.
// Um método que outra classe ou um evento define nem sempre usa todos os parâmetros
{$WARN 5024 OFF}
// Converter um Variant gera um aviso a cada linha, que apareceria no projeto de quem usa
{$WARN 6058 OFF}

{ TCDQuery }

constructor TCDQuery.Create(AOwner: TComponent);
begin
  FOverwrite := TFPList.Create;
  inherited Create(AOwner);
  // Traz tudo de uma vez e continua aberta depois do Commit, para não prender o banco
  PacketRecords := -1;
  Options := [sqoKeepOpenOnCommit];
  FDetectConflicts := True;
end;

destructor TCDQuery.Destroy;
begin
  SetConnection(nil);
  inherited Destroy;
  FOverwrite.Free;
end;

{$IF FPC_FULLVERSION < 30204}
{ O FPC 3.2.2 não deixa passar para um texto longo o valor que veio do banco }
function TCDQuery.CreateBlobStream(Field: TField; Mode: TBlobStreamMode): TStream;
begin
  if (Mode = bmWrite) and (State = dsRefreshFields) then
    Result := TBufBlobStream.Create(Field as TBlobField, Mode)
  else
    Result := inherited CreateBlobStream(Field, Mode);
end;
{$ENDIF}

procedure TCDQuery.Bind;
begin
  if FConnection = nil then
  begin
    Database := nil;
    Transaction := nil;
  end
  else
  begin
    Database := FConnection.FNative;
    Transaction := FConnection.FTransaction;
  end;
end;

procedure TCDQuery.SetConnection(AValue: TCDConnection);
begin
  if AValue = FConnection then
    Exit;
  Close;
  if FConnection <> nil then
  begin
    FConnection.FQueries.Remove(Self);
    FConnection.RemoveFreeNotification(Self);
  end;
  FConnection := AValue;
  if FConnection <> nil then
  begin
    FConnection.FQueries.Add(Self);
    FConnection.FreeNotification(Self);
  end;
  Bind;
end;

procedure TCDQuery.Notification(AComponent: TComponent; Operation: TOperation);
begin
  inherited Notification(AComponent, Operation);
  if (Operation = opRemove) and (AComponent = FConnection) then
    SetConnection(nil);
end;

function TCDQuery.IsInternal: Boolean;
begin
  Result := (FConnection = nil) and (Database <> nil);
end;

procedure TCDQuery.BuildSQL;
begin
  // Aqui quem escreve o SQL é o programa
end;

procedure TCDQuery.Ready;
begin
  if IsInternal then
    Exit;
  if FConnection = nil then
    raise ECDDatabaseError.Create(ekOption, 'Informe a conexão em Connection');
  BuildSQL;
  if Trim(SQL.Text) = '' then
    raise ECDDatabaseError.Create(ekOption, 'O SQL está vazio');
  if CDHasSecondCommand(SQL.Text, FConnection.FDriver.BackslashEscapes) then
    raise ECDDatabaseError.Create(ekSQL, 'Há mais de um comando no SQL. Execute um de cada vez',
      0, '', SQL.Text);
  FConnection.Open;
end;

function TCDQuery.GetMasterSource: TDataSource;
begin
  Result := DataSource;
end;

procedure TCDQuery.SetMasterSource(AValue: TDataSource);
begin
  DataSource := AValue;
end;

procedure TCDQuery.ChooseActive(AValue: Boolean);
begin
  // Fora de SetActive, que também é chamado ao trocar a conexão e perderia a escolha
  if csDesigning in ComponentState then
    FWantActive := AValue
  else
    SetActive(AValue);
end;

function TCDQuery.GetActive: Boolean;
begin
  if csDesigning in ComponentState then
    Result := FWantActive
  else
    Result := inherited Active;
end;

procedure TCDQuery.SetActive(Value: Boolean);
begin
  // Abrir o formulário no designer não pode sair consultando o banco
  if Value and (csDesigning in ComponentState) then
    Exit;
  if Value and not Active and not (csLoading in ComponentState) then
    Ready;
  inherited SetActive(Value);
end;

procedure TCDQuery.OpenCursor(InfoQuery: Boolean);
begin
  if IsInternal then
  begin
    inherited OpenCursor(InfoQuery);
    Exit;
  end;
  try
    inherited OpenCursor(InfoQuery);
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

// Os campos do formulário precisam ser os do SQL. O FPC não confere o tipo, e mostraria outro valor
procedure TCDQuery.CheckFormFields;
const
  TextTypes = [ftString, ftFixedChar];
  WholeTypes = [ftInteger, ftAutoInc];
var
  Def: TFieldDef;
  Field: TField;
  I: Integer;
  Same: Boolean;
begin
  if DefaultFields then
    Exit;
  for I := 0 to Fields.Count - 1 do
  begin
    Field := Fields[I];
    if not (Field.FieldKind in [fkData, fkInternalCalc]) then
      Continue;
    Def := nil;
    if FieldDefs.IndexOf(Field.FieldName) >= 0 then
      Def := FieldDefs[FieldDefs.IndexOf(Field.FieldName)];
    if Def = nil then
      raise ECDDatabaseError.Create(ekOption, Format('%s tem o campo %s, que o SQL não devolve. '
        + 'Apague o campo na janela Campos, ou ponha a coluna no SQL', [Name, Field.FieldName]),
        0, '', SQL.Text);
    // Um valor com casas pode aparecer como dinheiro, e um número automático é um inteiro
    Same := (Def.FieldClass = nil) or (Field.DataType = Def.DataType)
      or (Field.DataType in TextTypes) and (Def.DataType in TextTypes)
      or (Field.DataType = ftCurrency) and (Def.DataType = ftFloat)
      or (Field.DataType in WholeTypes) and (Def.DataType in WholeTypes);
    if not Same then
      raise ECDDatabaseError.Create(ekOption, Format('O campo %s de %s é %s, e no banco ele é %s. '
        + 'Apague o campo na janela Campos e adicione de novo', [Field.FieldName, Name,
        Field.ClassName, Def.FieldClass.ClassName]), 0, '', SQL.Text);
  end;
end;

// Ler de novo não passa por DoAfterOpen, e a transação da leitura ficaria aberta. Os registros só
// chegam depois de InternalRefresh
procedure TCDQuery.DoAfterRefresh;
begin
  if not IsInternal then
  begin
    if (PacketRecords = -1) and (Cursor <> nil) then
      FConnection.FDriver.Release(FConnection.FNative, Cursor);
    FConnection.EndCommand(True);
  end;
  inherited DoAfterRefresh;
end;

procedure TCDQuery.InternalRefresh;
begin
  if IsInternal then
  begin
    inherited InternalRefresh;
    Exit;
  end;
  try
    inherited InternalRefresh;
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

// O SQLdb só procura a chave primária quando os campos não são do formulário
procedure TCDQuery.MarkKey;
var
  F: TField;
  I: Integer;
  Key: String;
begin
  if DefaultFields then
    Exit;
  // Um campo calculado ou de outra tabela não é uma coluna a gravar
  for I := 0 to Fields.Count - 1 do
    if Fields[I].FieldKind <> fkData then
      Fields[I].ProviderFlags := [];
  // Outro SQL pode ser de outra tabela
  for Key in FMarkedKey do
  begin
    F := FindField(Key);
    if F <> nil then
      F.ProviderFlags := F.ProviderFlags - [pfInKey];
  end;
  FMarkedKey := nil;
  if (TableName = '') or not UsePrimaryKeyAsKey or UniDirectional or ReadOnly then
    Exit;
  // Quem escolheu a chave no Inspetor sabe o que quer
  for I := 0 to Fields.Count - 1 do
    if pfInKey in Fields[I].ProviderFlags then
      Exit;
  UpdateServerIndexDefs;
  for I := 0 to ServerIndexDefs.Count - 1 do
    if ixPrimary in ServerIndexDefs[I].Options then
      FMarkedKey := ServerIndexDefs[I].Fields.Split([';']);
  // Com uma parte da chave, a mudança atingiria outros registros
  for Key in FMarkedKey do
    if FindField(Key) = nil then
      FMarkedKey := nil;
  for Key in FMarkedKey do
  begin
    F := FieldByName(Key);
    F.ProviderFlags := F.ProviderFlags + [pfInKey];
  end;
end;

procedure TCDQuery.InternalOpen;
begin
  if IsInternal then
  begin
    inherited InternalOpen;
    Exit;
  end;
  try
    inherited InternalOpen;
    CheckFormFields;
    MarkKey;
  except
    on E: ECDDatabaseError do
      raise;
    on E: Exception do
    begin
      CheckFormFields;
      FConnection.Fail(E, SQL.Text);
    end;
  end;
end;

procedure TCDQuery.DoAfterOpen;
begin
  if not IsInternal then
  begin
    if (PacketRecords = -1) and (Cursor <> nil) then
      FConnection.FDriver.Release(FConnection.FNative, Cursor);
    FConnection.EndCommand(True);
    // Quem confere se a chave falta é o banco, que pode preenchê-la
    if KeyField <> nil then
      KeyField.Required := False;
  end;
  inherited DoAfterOpen;
end;

procedure TCDQuery.ExecSQL;
begin
  if IsInternal then
  begin
    inherited ExecSQL;
    Exit;
  end;
  Ready;
  try
    inherited ExecSQL;
    FConnection.EndCommand(True);
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

procedure TCDQuery.ReplaceSQL(const ASQL: String);
begin
  Close;
  if TrimRight(SQL.Text) <> TrimRight(ASQL) then
    SQL.Text := ASQL;
end;

procedure TCDQuery.SetValues(const AValues: array of Variant);
var
  I: Integer;
  Names: String;
  P: TParam;
begin
  if Length(AValues) <> Params.Count then
  begin
    Names := '';
    for I := 0 to Params.Count - 1 do
    begin
      if I > 0 then
        Names := Names + ', ';
      Names := Names + ':' + Params[I].Name;
    end;
    if Names = '' then
      Names := 'O SQL não tem parâmetros, como :id'
    else if Params.Count = 1 then
      Names := 'O SQL pede 1 valor, para ' + Names
    else
      Names := Format('O SQL pede %d valores, para %s', [Params.Count, Names]);
    if Length(AValues) = 1 then
      Names := Names + ', e recebeu 1'
    else
      Names := Names + Format(', e recebeu %d', [Length(AValues)]);
    raise ECDDatabaseError.Create(ekOption, Names, 0, '', SQL.Text);
  end;
  for I := 0 to High(AValues) do
  begin
    P := Params[I];
    P.Clear;
    if VarIsNull(AValues[I]) or VarIsEmpty(AValues[I]) then
      Continue;
    if VarIsOrdinal(AValues[I]) and not VarIsBool(AValues[I]) then
    begin
      // Um número pequeno viria com um tipo de 8 ou 16 bits, que nem todo banco conhece
      if (AValues[I] >= Low(Integer)) and (AValues[I] <= High(Integer)) then
        P.AsInteger := AValues[I]
      else
        P.AsLargeInt := AValues[I];
    end
    else
    begin
      // O tipo é o do valor de agora, e não o da vez anterior
      P.DataType := ftUnknown;
      P.Value := AValues[I];
    end;
  end;
end;

procedure TCDQuery.Open(const ASQL: String);
begin
  ReplaceSQL(ASQL);
  Open;
end;

procedure TCDQuery.Open(const ASQL: String; const AValues: array of Variant);
begin
  ReplaceSQL(ASQL);
  Open(AValues);
end;

procedure TCDQuery.Open(const AValues: array of Variant);
begin
  Close;
  SetValues(AValues);
  Open;
end;

function TCDQuery.ExecSQL(const ASQL: String): Integer;
begin
  ReplaceSQL(ASQL);
  Self.ExecSQL;
  Result := RowsAffected;
end;

function TCDQuery.ExecSQL(const ASQL: String; const AValues: array of Variant): Integer;
begin
  ReplaceSQL(ASQL);
  Result := ExecSQL(AValues);
end;

function TCDQuery.ExecSQL(const AValues: array of Variant): Integer;
begin
  Close;
  SetValues(AValues);
  Self.ExecSQL;
  Result := RowsAffected;
end;

procedure TCDQuery.DoAfterPost;
begin
  if not FCachedUpdates then
    ApplyUpdates(0);
  inherited DoAfterPost;
end;

procedure TCDQuery.DoAfterDelete;
begin
  if not FCachedUpdates then
    try
      ApplyUpdates(0);
    except
      // O banco recusou: o registro volta para a tela
      if ChangeCount = 1 then
        CancelUpdates;
      raise;
    end;
  inherited DoAfterDelete;
end;

procedure TCDQuery.ApplyUpdates(MaxErrors: Integer);
begin
  if MaxErrors <> 0 then
    raise ECDDatabaseError.Create(ekOption, 'A gravação é sempre tudo ou nada: use ApplyUpdates sem número');
  if Assigned(OnUpdateError) then
    raise ECDDatabaseError.Create(ekOption,
      'OnUpdateError não é usado aqui. Use OnConflict, ou trate o erro de ApplyUpdates');
  CheckBrowseMode;
  if ChangeCount = 0 then
    Exit;
  FGenerated := nil;
  FFilled := nil;
  FFilledAt := 0;
  FConnection.StartTransaction;
  // A lista de mudanças só pode ser limpa depois do Commit
  ManualMergeChangeLog := True;
  try
    try
      {$IF FPC_FULLVERSION < 30204}
      FFailure := nil;
      OnUpdateError := @KeepOldValues;
      try
        inherited ApplyUpdates(0);
      finally
        OnUpdateError := nil;
      end;
      if FFailure <> nil then
        raise FFailure;
      {$ELSE}
      inherited ApplyUpdates(0);
      {$ENDIF}
      FConnection.Commit;
    except
      on E: Exception do
      begin
        if FConnection.InTransaction then
          FConnection.Rollback;
        ForgetGenerated;
        // O SQLdb embrulha o erro em outro; quem grava quer o de dentro
        if (E is EUpdateError) and (EUpdateError(E).OriginalException is ECDDatabaseError) then
          raise ECDDatabaseError(EUpdateError(E).OriginalException).Copy;
        raise;
      end;
    end;
    // Passa de novo por ela sem tocar no banco, só para dar cada mudança por encerrada
    ManualMergeChangeLog := False;
    FSaved := True;
    inherited ApplyUpdates(0);
  finally
    FSaved := False;
    ManualMergeChangeLog := False;
    FGenerated := nil;
    FFilled := nil;
    FreeAndNil(FReader);
  end;
  // A chave que o banco deu e o valor que outra pessoa gravou mudaram sem a tela saber
  DataEvent(deDataSetChange, 0);
end;

{$IF FPC_FULLVERSION >= 30204}
function TCDQuery.ApplyRecUpdateEx(UpdateKind: TUpdateKind): TApplyRecUpdateResult;
begin
  if FSaved then
  begin
    ShowFilled;
    Result := Default(TApplyRecUpdateResult);
    Result.Response := rrApply;
    Exit;
  end;
  Result := inherited ApplyRecUpdateEx(UpdateKind);
  // Com rrApply os valores antigos seriam apagados já, e um erro mais à frente os perderia
  if Result.Response = rrApply then
    Result.Response := rrSkip;
end;

procedure TCDQuery.ApplyRecUpdate(UpdateKind: TUpdateKind);
begin
  SaveRecord(UpdateKind);
end;
{$ELSE}
type
  // No FPC 3.2.2 só um erro deixa pular um registro sem apagar os valores antigos dele
  ECDSaved = class(EDatabaseError);

procedure TCDQuery.ApplyRecUpdate(UpdateKind: TUpdateKind);
begin
  if FSaved then
  begin
    ShowFilled;
    Exit;
  end;
  SaveRecord(UpdateKind);
  raise ECDSaved.Create('Registro gravado');
end;

procedure TCDQuery.KeepOldValues(Sender: TObject; DataSet: TCustomBufDataset; E: EUpdateError;
  UpdateKind: TUpdateKind; var Response: TResolverResponse);
begin
  if E.OriginalException is ECDSaved then
  begin
    Response := rrSkip;
    Exit;
  end;
  Response := rrAbort;
  // O SQLdb libera E logo depois daqui
  if E.OriginalException is ECDDatabaseError then
    FFailure := ECDDatabaseError(E.OriginalException).Copy
  else
    FFailure := EDatabaseError.Create(E.OriginalException.Message);
end;
{$ENDIF}

function TCDQuery.KeyField: TField;
var
  I: Integer;
begin
  Result := nil;
  for I := 0 to Fields.Count - 1 do
    if pfInKey in Fields[I].ProviderFlags then
    begin
      if (Result <> nil)
        or not (Fields[I].DataType in [ftAutoInc, ftSmallint, ftInteger, ftWord, ftLargeint]) then
        Exit(nil);
      Result := Fields[I];
    end;
end;

{ O campo tem o mesmo valor de antes. Na dúvida responde que não: uma mudança não pode se perder }
function Unchanged(AField: TField): Boolean;
var
  Old, New: Variant;
begin
  if AField.IsNull or VarIsNull(AField.OldValue) then
    Exit(AField.IsNull and VarIsNull(AField.OldValue));
  Old := AField.OldValue;
  New := AField.Value;
  if VarIsArray(Old) or VarIsArray(New) then
    Exit(False);
  // Como texto, uma data perde os milésimos, e um número, as últimas casas
  if (VarType(Old) in [varDate, varDouble, varSingle]) and (VarType(New) = VarType(Old)) then
    Exit(Double(Old) = Double(New));
  Result := VarToStr(Old) = VarToStr(New);
end;

{ Deixa de fora do UPDATE os campos que não mudaram. O SQLdb gravaria todos: o banco recusa até o
  mesmo valor em uma coluna que só ele preenche, e a mudança de outra pessoa seria desfeita.
  Falso: nada mudou }
function TCDQuery.SkipUnchanged(out ASkipped: TFPList): Boolean;
var
  F: TField;
  I: Integer;
begin
  Result := False;
  ASkipped := TFPList.Create;
  for I := 0 to Fields.Count - 1 do
  begin
    F := Fields[I];
    if not (pfInUpdate in F.ProviderFlags) or F.ReadOnly then
      Continue;
    if (FOverwrite.IndexOf(F) < 0) and Unchanged(F) then
    begin
      ASkipped.Add(F);
      F.ProviderFlags := F.ProviderFlags - [pfInUpdate];
    end
    else
      Result := True;
  end;
end;

procedure TCDQuery.SaveRecord(UpdateKind: TUpdateKind);
var
  Generated: Boolean;
  I: Integer;
  Key: TField;
  Saved: TDataSetState;
  Skipped: TFPList;
begin
  try
    SetLength(FFilled, Length(FFilled) + 1);
    FOverwrite.Clear;
    if (UpdateKind <> ukInsert) and not CheckConflict(UpdateKind) then
      Exit;
    // Um UPDATE escrito à mão recebe todos os campos
    if (UpdateKind = ukModify) and (Trim(UpdateSQL.Text) = '') then
    begin
      try
        if SkipUnchanged(Skipped) then
        begin
          inherited ApplyRecUpdate(UpdateKind);
          ReadBack;
        end;
      finally
        for I := 0 to Skipped.Count - 1 do
          TField(Skipped[I]).ProviderFlags := TField(Skipped[I]).ProviderFlags + [pfInUpdate];
        Skipped.Free;
      end;
      Exit;
    end;
    Key := KeyField;
    Generated := (UpdateKind = ukInsert) and (Key <> nil) and Key.IsNull;
    // O SQLdb já busca sozinho a chave de um ftAutoInc; nos outros, ela vem com o próprio INSERT
    if Generated and (Key.DataType <> ftAutoInc) then
      Key.ProviderFlags := Key.ProviderFlags + [pfRefreshOnInsert];
    try
      inherited ApplyRecUpdate(UpdateKind);
    finally
      if Generated then
        Key.ProviderFlags := Key.ProviderFlags - [pfRefreshOnInsert];
    end;
    if Generated then
    begin
      SetLength(FGenerated, Length(FGenerated) + 1);
      // A chave já está no registro, mas a tela só a recebe no fim da gravação
      Saved := SetTempState(dsRefreshFields);
      try
        FGenerated[High(FGenerated)] := Key.Value;
      finally
        RestoreState(Saved);
      end;
    end;
    if (UpdateKind = ukInsert) and (Trim(InsertSQL.Text) = '') then
      ReadBack;
  except
    on E: ECDDatabaseError do
      raise;
    on E: EDatabaseError do
      raise FConnection.FDriver.Translate(FConnection.FNative, E, '');
  end;
end;

procedure TCDQuery.ForgetGenerated;
var
  Here: TBookmark;
  I: Integer;
  Saved: TDataSetState;
  WasFiltered: Boolean;
begin
  if Length(FGenerated) = 0 then
    Exit;
  // Essas chaves foram desfeitas junto com o resto, e o banco pode dá-las a outro registro
  DisableControls;
  Here := GetBookmark;
  WasFiltered := Filtered;
  try
    // Um registro escondido pelo filtro também tem de perder a chave
    Filtered := False;
    for I := 0 to High(FGenerated) do
    begin
      if not Locate(KeyField.FieldName, FGenerated[I], []) then
        Continue;
      Saved := SetTempState(dsRefreshFields);
      try
        KeyField.Clear;
      finally
        RestoreState(Saved);
      end;
    end;
    Filtered := WasFiltered;
    if BookmarkValid(Here) then
      GotoBookmark(Here);
    Resync([]);
  finally
    EnableControls;
  end;
end;

function SameValue(AField: TField; const AOriginal: Variant): Boolean;
begin
  if AField.IsNull or VarIsNull(AOriginal) then
    Exit(AField.IsNull and VarIsNull(AOriginal));
  Result := VarToStr(AField.Value) = VarToStr(AOriginal);
end;

// Quem trata OnConflict decide. Sem resposta, é um erro
procedure TCDQuery.AskConflict(const ADifferences: TCDFieldConflicts; ADeleted: Boolean;
  AKind: TUpdateKind; out AAction: TCDConflictAction);
var
  Conflict: ECDConflictError;
begin
  Conflict := ECDConflictError.Create(TableName, ADifferences, ADeleted);
  AAction := caStop;
  try
    if Assigned(FOnConflict) then
      FOnConflict(Self, Conflict, AAction);
    // Um registro que não existe mais não tem como ser mudado
    if (AAction = caStop) or (ADeleted and (AKind = ukModify)) then
      raise Conflict;
  except
    if ExceptObject <> Conflict then
      Conflict.Free;
    raise;
  end;
  Conflict.Free;
end;

procedure TCDQuery.DoOnNewRecord;
begin
  if not IsInternal then
    CDWriteDefaults(Self);
  inherited DoOnNewRecord;
end;

function TCDQuery.SaveConnection: TObject;
begin
  Result := FConnection;
end;

procedure TCDQuery.BeginSave;
begin
  if FConnection = nil then
    raise ECDDatabaseError.Create(ekOption, 'Informe a conexão em Connection de ' + Name);
  FConnection.StartTransaction;
end;

procedure TCDQuery.EndSave(ASucceeded: Boolean);
begin
  if ASucceeded then
    FConnection.Commit
  else if FConnection.InTransaction then
    FConnection.Rollback;
end;

{ As mudanças de um TCDMemTable, uma a uma pela chave primária, na tabela do SQL desta consulta. Os
  registros dela não mudam }
procedure TCDQuery.SaveChanges(AChanges: TCDChanges);
var
  Change: TCDChange;
  Columns: array of Integer; // o lugar em AChanges de cada campo de Row
  KeyCount: Integer;
  Row: TCDQuery;
  Table: String;

  procedure Prepare;
  var
    I: Integer;
    List, Where: String;
    Schema: TCDQuery;

    procedure Add(AField: TField);
    begin
      if List <> '' then
        List := List + ', ';
      List := List + FConnection.QuoteName(AField.FieldName);
      SetLength(Columns, Length(Columns) + 1);
      Columns[High(Columns)] := AChanges.IndexOf(AField.FieldName);
    end;

  begin
    List := '';
    Where := '';
    Schema := TCDQuery.Create(nil);
    try
      Schema.Connection := FConnection;
      Schema.Open('select * from ' + Table + ' where 1 = 0');
      // As chaves primeiro
      for I := 0 to Schema.Fields.Count - 1 do
        if pfInKey in Schema.Fields[I].ProviderFlags then
        begin
          Add(Schema.Fields[I]);
          if Columns[High(Columns)] < 0 then
            raise ECDDatabaseError.Create(ekOption, 'Falta o campo ' + Schema.Fields[I].FieldName
              + ', que é a chave primária de ' + Table + '. Ponha-o no SQL e na tabela');
          if Where <> '' then
            Where := Where + ' and ';
          Where := Where + FConnection.QuoteName(Schema.Fields[I].FieldName) + ' = :K' + IntToStr(KeyCount);
          Inc(KeyCount);
        end;
      if KeyCount = 0 then
        raise ECDDatabaseError.Create(ekOption, 'A tabela ' + Table + ' não tem chave primária, e sem '
          + 'ela não dá para saber qual registro mudar');
      for I := 0 to Schema.Fields.Count - 1 do
        if not (pfInKey in Schema.Fields[I].ProviderFlags)
          and (AChanges.IndexOf(Schema.Fields[I].FieldName) >= 0) then
          Add(Schema.Fields[I]);
      Row.SQL.Text := 'select ' + List + ' from ' + Table + ' where ' + Where;
      for I := 0 to KeyCount - 1 do
        if Schema.FieldByName(AChanges.Names[Columns[I]]).DataType = ftAutoInc then
          Row.Params[I].DataType := ftInteger
        else
          Row.Params[I].DataType := Schema.FieldByName(AChanges.Names[Columns[I]]).DataType;
    finally
      Schema.Free;
    end;
  end;

  // O registro do banco com esta chave. Sem valores, nenhum
  procedure Find(const AValues: TCDValues);
  var
    I: Integer;
    Kind: TFieldType;
  begin
    Row.Close;
    for I := 0 to KeyCount - 1 do
    begin
      Kind := Row.Params[I].DataType;
      Row.Params[I].Clear;
      Row.Params[I].DataType := Kind;
      if (AValues <> nil) and not AValues[Columns[I]].IsNull then
        Row.Params[I].Value := CDShownValue(AValues[Columns[I]]);
    end;
    Row.Open;
  end;

  // Como o registro ficou, para a tabela na memória mostrar o mesmo
  procedure Read;
  var
    I: Integer;
  begin
    for I := 0 to High(Columns) do
      Change.After[Columns[I]] := CDReadValue(Row.Fields[I]);
  end;

  // Falso se não há o que gravar
  function Agreed(out AAll: Boolean): Boolean;
  var
    Action: TCDConflictAction;
    Differences: TCDFieldConflicts;
    I: Integer;
    Theirs: TCDValue;
  begin
    AAll := False;
    Differences := nil;
    if not Row.IsEmpty then
    begin
      if FDetectConflicts then
        for I := 0 to High(Columns) do
        begin
          Theirs := CDReadValue(Row.Fields[I]);
          if CDSameValue(Theirs, Change.Before[Columns[I]]) then
            Continue;
          SetLength(Differences, Length(Differences) + 1);
          with Differences[High(Differences)] do
          begin
            FieldName := Row.Fields[I].FieldName;
            Original := CDShownValue(Change.Before[Columns[I]]);
            Mine := Null;
            if Change.Kind = ukModify then
              Mine := CDShownValue(Change.After[Columns[I]]);
          end;
          Differences[High(Differences)].Theirs := CDShownValue(Theirs);
        end;
      if Differences = nil then
        Exit(True);
    end;
    AskConflict(Differences, Row.IsEmpty, Change.Kind, Action);
    AAll := True;
    Result := (Action = caKeepMine) and not Row.IsEmpty;
    if not Result and (Change.Kind = ukModify) then
      Read;
  end;

  procedure Save;
  var
    All: Boolean;
    I: Integer;
    Key: TCDValues;
    Value: TCDValue;
  begin
    if Change.Kind = ukInsert then
    begin
      Find(nil);
      Row.Append;
      for I := 0 to High(Columns) do
      begin
        Value := Change.After[Columns[I]];
        // Um número que a tabela deu fica para o banco dar
        if Value.IsNull or (I < KeyCount) and (Change.GivenID <> 0) and VarIsOrdinal(Value.Data)
          and (Value.Data = Change.GivenID) then
          Continue;
        CDWriteValue(Row.Fields[I], Value);
      end;
      Row.Post;
    end
    else
    begin
      Find(Change.Before);
      if not Agreed(All) then
        Exit;
      if Change.Kind = ukDelete then
      begin
        Row.Delete;
        Exit;
      end;
      Row.Edit;
      for I := 0 to High(Columns) do
        if All or not CDSameValue(Change.Before[Columns[I]], Change.After[Columns[I]]) then
          CDWriteValue(Row.Fields[I], Change.After[Columns[I]]);
      if not Row.Modified then
      begin
        Row.Cancel;
        Exit;
      end;
      Row.Post;
    end;
    Key := nil;
    SetLength(Key, Length(AChanges.Names));
    for I := 0 to KeyCount - 1 do
      Key[Columns[I]] := CDReadValue(Row.Fields[I]);
    Find(Key);
    if not Row.IsEmpty then
      Read;
  end;

begin
  if FConnection = nil then
    raise ECDDatabaseError.Create(ekOption, 'Informe a conexão em Connection');
  FConnection.StartTransaction;
  Row := TCDQuery.Create(nil);
  try
    try
      Columns := nil;
      KeyCount := 0;
      // Só ao preparar o SQLdb diz de que tabela é o SQL
      if TableName = '' then
      begin
        Ready;
        inherited Prepare;
      end;
      Table := TableName;
      if Table = '' then
        raise ECDDatabaseError.Create(ekOption, 'O SQL de ' + Name + ' não é de uma tabela só. Para '
          + 'gravar, use um TCDQuery com um SELECT só da tabela que muda', 0, '', SQL.Text);
      Row.Connection := FConnection;
      Row.FNoReadBack := True;
      Prepare;
      for Change in AChanges.Items do
      begin
        AChanges.Failed := Change;
        Save;
      end;
      AChanges.Failed := nil;
      Row.Close;
      FConnection.Commit;
    except
      Row.Free;
      Row := nil;
      if FConnection.InTransaction then
        FConnection.Rollback;
      raise;
    end;
  finally
    Row.Free;
  end;
end;

{ Abre em ARow o registro atual como está no banco, pela chave de antes ou pela de agora.
  Falso: a consulta não traz a chave }
function TCDQuery.OpenRow(ARow: TCDQuery; AOriginal, ALock: Boolean): Boolean;
var
  I: Integer;
  Text, Where: String;
begin
  Where := '';
  for I := 0 to Fields.Count - 1 do
    if pfInKey in Fields[I].ProviderFlags then
    begin
      if Where <> '' then
        Where := Where + ' and ';
      Where := Where + FConnection.QuoteName(Fields[I].FieldName) + ' = :K' + IntToStr(I);
    end;
  Result := Where <> '';
  if not Result then
    Exit;
  Text := 'select * from ' + TableName + ' where ' + Where;
  if ALock then
    Text := Text + FConnection.FDriver.LockClause;
  ARow.Close;
  // Com o mesmo SQL, continua preparada
  if ARow.SQL.Text <> Text then
  begin
    ARow.Connection := FConnection;
    ARow.SQL.Text := Text;
  end;
  for I := 0 to Fields.Count - 1 do
    if pfInKey in Fields[I].ProviderFlags then
    begin
      ARow.ParamByName('K' + IntToStr(I)).DataType := Fields[I].DataType;
      if AOriginal then
        ARow.ParamByName('K' + IntToStr(I)).Value := Fields[I].OldValue
      else
        ARow.ParamByName('K' + IntToStr(I)).Value := Fields[I].Value;
    end;
  ARow.Open;
end;

{ Guarda o que o banco preencheu ou arredondou no registro que acabou de ser gravado. Sem isso, a
  próxima mudança nele pareceria um conflito com outra pessoa }
procedure TCDQuery.ReadBack;
var
  I, Row: Integer;
  Saved: TDataSetState;
  Theirs: TField;
begin
  if FNoReadBack or (TableName = '') then
    Exit;
  if FReader = nil then
    FReader := TCDQuery.Create(nil);
  Row := High(FFilled);
  // Uma chave que o banco acabou de dar só está no registro, e ainda não na tela
  Saved := SetTempState(dsRefreshFields);
  try
    if not OpenRow(FReader, False, False) or (FReader.RecordCount <> 1) then
      Exit;
    for I := 0 to Fields.Count - 1 do
    begin
      Theirs := FReader.FindField(Fields[I].FieldName);
      if (Fields[I].FieldKind <> fkData) or (Theirs = nil) or SameValue(Theirs, Fields[I].Value) then
        Continue;
      SetLength(FFilled[Row], Length(FFilled[Row]) + 1);
      FFilled[Row][High(FFilled[Row])].Field := Fields[I];
      FFilled[Row][High(FFilled[Row])].Value := Theirs.Value;
    end;
  finally
    RestoreState(Saved);
  end;
end;

{ Depois do Commit, passa para o registro o que ReadBack guardou }
procedure TCDQuery.ShowFilled;
var
  I: Integer;
  Saved: TDataSetState;
begin
  if (FFilledAt <= High(FFilled)) and (FFilled[FFilledAt] <> nil) then
  begin
    Saved := SetTempState(dsRefreshFields);
    try
      for I := 0 to High(FFilled[FFilledAt]) do
        FFilled[FFilledAt][I].Field.Value := FFilled[FFilledAt][I].Value;
    finally
      RestoreState(Saved);
    end;
  end;
  Inc(FFilledAt);
end;

function TCDQuery.CheckConflict(AKind: TUpdateKind): Boolean;
var
  Action: TCDConflictAction;
  Current: TCDQuery;
  F, Theirs: TField;
  Differences: TCDFieldConflicts;
  I: Integer;
begin
  Result := True;
  // Com o comando escrito à mão, quem confere é ele
  if ((AKind = ukModify) and (Trim(UpdateSQL.Text) <> ''))
    or ((AKind = ukDelete) and (Trim(DeleteSQL.Text) <> '')) then
    Exit;
  Current := TCDQuery.Create(nil);
  try
    if not OpenRow(Current, True, True) then
      raise ECDDatabaseError.Create(ekOption, 'A consulta não traz a chave primária de ' + TableName
        + ', e sem ela a mudança poderia atingir outros registros. Ponha a chave no SQL e, se há '
        + 'campos no formulário, adicione o dela');
    if Current.RecordCount > 1 then
      raise ECDDatabaseError.Create(ekOption, 'A consulta traz só uma parte da chave primária de '
        + TableName + ', e a mudança atingiria ' + IntToStr(Current.RecordCount) + ' registros');

    Differences := nil;
    if Current.RecordCount = 1 then
    begin
      if not FDetectConflicts then
        Exit;
      for I := 0 to Fields.Count - 1 do
      begin
        F := Fields[I];
        Theirs := Current.FindField(F.FieldName);
        if (F.FieldKind <> fkData) or (Theirs = nil) or SameValue(Theirs, F.OldValue) then
          Continue;
        SetLength(Differences, Length(Differences) + 1);
        Differences[High(Differences)].FieldName := F.FieldName;
        Differences[High(Differences)].Original := F.OldValue;
        if AKind = ukModify then
          Differences[High(Differences)].Mine := F.Value
        else
          Differences[High(Differences)].Mine := Null;
        Differences[High(Differences)].Theirs := Theirs.Value;
      end;
      if Differences = nil then
        Exit;
    end;

    AskConflict(Differences, Current.RecordCount = 0, AKind, Action);
    Result := (Action = caKeepMine) and (Current.RecordCount > 0);
    // Gravar por cima vale também para o que só a outra pessoa mudou
    for I := 0 to High(Differences) do
      FOverwrite.Add(FieldByName(Differences[I].FieldName));
    if (Action = caKeepTheirs) and (AKind = ukModify) then
      TakeTheirs(Current);
  finally
    Current.Free;
  end;
end;

procedure TCDQuery.TakeTheirs(ACurrent: TDataSet);
var
  I: Integer;
  Saved: TDataSetState;
  Theirs: TField;
begin
  Saved := SetTempState(dsRefreshFields);
  try
    for I := 0 to Fields.Count - 1 do
    begin
      Theirs := ACurrent.FindField(Fields[I].FieldName);
      if (Fields[I].FieldKind = fkData) and (Theirs <> nil) then
        Fields[I].Value := Theirs.Value;
    end;
  finally
    RestoreState(Saved);
  end;
end;

{ TCDConnection }

constructor TCDConnection.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FQueries := TFPList.Create;
  FListeners := TFPList.Create;
  FSQLite := TCDSQLiteOptions.Create;
  FServer := TCDServerOptions.Create;
  CreateDriver;
end;

destructor TCDConnection.Destroy;
begin
  if FQueries <> nil then
    while FQueries.Count > 0 do
      TCDQuery(FQueries.Last).Connection := nil;
  if FNative <> nil then
    Close;
  FreeDriver;
  FServer.Free;
  FSQLite.Free;
  FQueries.Free;
  FListeners.Free;
  inherited Destroy;
end;

procedure TCDConnection.CreateDriver;
begin
  case FDatabase of
    dkSQLite: FDriver := TCDSQLiteDriver.Create(FSQLite);
    dkPostgreSQL: FDriver := TCDPostgreSQLDriver.Create(FServer);
    dkFirebird: FDriver := TCDFirebirdDriver.Create(FServer);
    dkMySQL: FDriver := TCDMySQLDriver.Create(FServer);
  end;
  FTransaction := TSQLTransaction.Create(nil);
  FNative := FDriver.CreateNative(nil);
  FNative.Transaction := FTransaction;
  SetOnLog(FOnLog);
  WatchCommands;
end;

// Sem ninguém acompanhando, nada é medido
procedure TCDConnection.WatchCommands;
begin
  if FListeners.Count > 0 then
    FDriver.Trace.OnCommand := @CommandDone
  else
    FDriver.Trace.OnCommand := nil;
end;

procedure TCDConnection.CommandDone(const ACommand: TCDMonitorCommand);
var
  I: Integer;
begin
  for I := FListeners.Count - 1 downto 0 do
    if I < FListeners.Count then
      TCDCommandListener(FListeners[I]).CommandDone(ACommand);
end;

procedure TCDConnection.AddListener(AListener: TCDCommandListener);
begin
  if FListeners.IndexOf(AListener) < 0 then
    FListeners.Add(AListener);
  WatchCommands;
end;

procedure TCDConnection.RemoveListener(AListener: TCDCommandListener);
begin
  FListeners.Remove(AListener);
  WatchCommands;
end;

procedure TCDConnection.FreeDriver;
begin
  FreeAndNil(FNative);
  FreeAndNil(FTransaction);
  FreeAndNil(FDriver);
end;

procedure TCDConnection.Loaded;
begin
  inherited Loaded;
  if FWantConnected and not (csDesigning in ComponentState) then
    Open;
end;

procedure TCDConnection.CheckClosed(const AProperty: String);
begin
  if FNative.Connected then
    raise ECDDatabaseError.Create(ekOption, 'Feche a conexão antes de mudar ' + AProperty);
end;

procedure TCDConnection.Fail(E: Exception; const ASQL: String);
var
  Translated: ECDDatabaseError;
begin
  // A tradução pergunta ao banco qual foi o erro, então vem antes de desfazer
  if E is ECDDatabaseError then
    Translated := ECDDatabaseError(E).Copy
  else
    Translated := FDriver.Translate(FNative, E, ASQL);
  if not FNative.Connected and (FSettings.Password = '') and CDPasswordRefused(Translated) then
    Translated.Message := 'Falta a senha do banco: informe Password antes de abrir ou marque '
      + '"Guardar a senha no formulário". O banco respondeu: ' + Translated.NativeMessage;
  try
    EndCommand(False);
  except
    // O primeiro erro é o que importa
  end;
  if (Translated.Kind = ekConnection) and FNative.Connected and Assigned(FOnConnectionLost) then
    FOnConnectionLost(Self);
  raise Translated;
end;

function TCDConnection.QuoteName(const AName: String): String;
begin
  Result := FNative.FieldNameQuoteChars[0] + AName + FNative.FieldNameQuoteChars[1];
end;

procedure TCDConnection.GetTableNames(AList: TStrings);
begin
  Open;
  try
    FNative.GetTableNames(AList, False);
  except
    on E: Exception do
      Fail(E, '');
  end;
  EndCommand(True);
end;

procedure TCDConnection.GetFieldNames(const ATable: String; AList: TStrings);
begin
  Open;
  try
    FNative.GetFieldNames(ATable, AList);
  except
    on E: Exception do
      Fail(E, '');
  end;
  EndCommand(True);
end;

procedure TCDConnection.EndCommand(ASucceeded: Boolean);
begin
  if (FLevel > 0) or not FTransaction.Active then
    Exit;
  if ASucceeded then
    FTransaction.Commit
  else
    FTransaction.Rollback;
end;

procedure TCDConnection.Open;
begin
  if FNative.Connected then
    Exit;
  try
    FDriver.Prepare(FNative, FSettings);
    FDriver.PrepareTransaction(FTransaction);
    FNative.Open;
    FDriver.Opened(FNative);
    if FDriver.OpenSQL <> '' then
    begin
      FNative.ExecuteDirect(FDriver.OpenSQL, FTransaction);
      FTransaction.Commit;
    end;
  except
    on E: Exception do
    begin
      try
        Fail(E, '');
      finally
        FNative.Close(True);
      end;
    end;
  end;
  FWantConnected := True;
end;

procedure TCDConnection.Close;
begin
  FWantConnected := False;
  if not FNative.Connected then
    Exit;
  try
    if FTransaction.Active then
      FTransaction.Rollback;
  except
    // Se o servidor caiu, ele mesmo já desfez
  end;
  FLevel := 0;
  FNative.Close(True);
end;

function TCDConnection.Ping: Boolean;
var
  Query: TCDQuery;
begin
  if not FNative.Connected then
    Exit(False);
  Result := True;
  Query := TCDQuery.Create(nil);
  try
    Query.Connection := Self;
    Query.SQL.Text := FDriver.PingSQL;
    try
      Query.Open;
    except
      // Outro erro qualquer ainda é uma resposta
      on E: ECDDatabaseError do
        Result := E.Kind <> ekConnection;
    end;
  finally
    Query.Free;
  end;
end;

function TCDConnection.Execute(const ASQL: String): Integer;
var
  Query: TCDQuery;
  Start: Int64;
begin
  if (FLevel = 0) and not CDHasSecondCommand(ASQL, FDriver.BackslashEscapes) then
  begin
    Open;
    try
      Start := CDClock;
      if not FTransaction.Active and FDriver.RunOutside(FNative, ASQL) then
      begin
        FDriver.Trace.Add(mkCommand, ASQL, Start);
        if Assigned(FOnLog) then
          FOnLog(Self, ASQL);
        Exit(0);
      end;
    except
      on E: Exception do
      begin
        FDriver.Trace.Add(mkCommand, ASQL, Start, E.Message);
        Fail(E, ASQL);
      end;
    end;
  end;
  Query := TCDQuery.Create(nil);
  try
    // Aqui não há parâmetros: dois-pontos dentro do texto são só texto
    Query.ParamCheck := False;
    Query.Connection := Self;
    Query.SQL.Text := ASQL;
    Query.ExecSQL;
    Result := Query.RowsAffected;
  finally
    Query.Free;
  end;
end;

function TCDConnection.Execute(const ASQL: String; const AValues: array of Variant): Integer;
var
  Query: TCDQuery;
begin
  Query := TCDQuery.Create(nil);
  try
    Query.Connection := Self;
    Result := Query.ExecSQL(ASQL, AValues);
  finally
    Query.Free;
  end;
end;

procedure TCDConnection.StartTransaction;
var
  Start: Int64;
begin
  Open;
  Start := CDClock;
  try
    if FLevel = 0 then
    begin
      FTransaction.StartTransaction;
      FDriver.Trace.Add(mkStart, 'START TRANSACTION', Start);
    end
    else
      FNative.ExecuteDirect('SAVEPOINT pascraft_' + IntToStr(FLevel), FTransaction);
  except
    on E: Exception do
      Fail(E, '');
  end;
  Inc(FLevel);
end;

procedure TCDConnection.Commit;
var
  Start: Int64;
begin
  if FLevel = 0 then
    raise ECDDatabaseError.Create(ekTransaction, 'Não há transação para confirmar');
  Start := CDClock;
  try
    if FLevel = 1 then
    begin
      FTransaction.Commit;
      FDriver.Trace.Add(mkCommit, 'COMMIT', Start);
    end
    else
      FNative.ExecuteDirect('RELEASE SAVEPOINT pascraft_' + IntToStr(FLevel - 1), FTransaction);
  except
    // A transação continua aberta: dá para corrigir e tentar de novo, ou desfazer
    on E: Exception do
    begin
      if FLevel = 1 then
        FDriver.Trace.Add(mkCommit, 'COMMIT', Start, E.Message);
      Fail(E, '');
    end;
  end;
  Dec(FLevel);
end;

procedure TCDConnection.Rollback;
var
  Point: String;
  Start: Int64;
begin
  if FLevel = 0 then
    raise ECDDatabaseError.Create(ekTransaction, 'Não há transação para desfazer');
  Start := CDClock;
  try
    if FLevel = 1 then
    begin
      FTransaction.Rollback;
      FDriver.Trace.Add(mkRollback, 'ROLLBACK', Start);
    end
    else
    begin
      Point := 'pascraft_' + IntToStr(FLevel - 1);
      FNative.ExecuteDirect('ROLLBACK TO SAVEPOINT ' + Point, FTransaction);
      FNative.ExecuteDirect('RELEASE SAVEPOINT ' + Point, FTransaction);
    end;
  except
    on E: Exception do
      Fail(E, '');
  end;
  Dec(FLevel);
end;

function TCDConnection.InTransaction: Boolean;
begin
  Result := FLevel > 0;
end;

procedure TCDConnection.NativeLog(Sender: TSQLConnection; EventType: TDBEventType;
  const Msg: String);
begin
  if Assigned(FOnLog) then
    FOnLog(Self, Msg);
end;

function TCDConnection.GetConnected: Boolean;
begin
  if [csDesigning, csLoading] * ComponentState <> [] then
    Result := FWantConnected
  else
    Result := FNative.Connected;
end;

procedure TCDConnection.SetConnected(AValue: Boolean);
begin
  if [csDesigning, csLoading] * ComponentState <> [] then
    FWantConnected := AValue
  else if AValue then
    Open
  else
    Close;
end;

procedure TCDConnection.SetDatabase(AValue: TCDDatabaseKind);
var
  I: Integer;
begin
  if AValue = FDatabase then
    Exit;
  CheckClosed('Database');
  FDatabase := AValue;
  for I := 0 to FQueries.Count - 1 do
  begin
    TCDQuery(FQueries[I]).Database := nil;
    TCDQuery(FQueries[I]).Transaction := nil;
  end;
  FreeDriver;
  CreateDriver;
  for I := 0 to FQueries.Count - 1 do
    TCDQuery(FQueries[I]).Bind;
end;

procedure TCDConnection.SetDatabaseName(const AValue: String);
begin
  if AValue = FSettings.DatabaseName then
    Exit;
  CheckClosed('DatabaseName');
  FSettings.DatabaseName := AValue;
end;

procedure TCDConnection.SetHostName(const AValue: String);
begin
  if AValue = FSettings.HostName then
    Exit;
  CheckClosed('HostName');
  FSettings.HostName := AValue;
end;

procedure TCDConnection.SetPassword(const AValue: String);
begin
  if AValue = FSettings.Password then
    Exit;
  CheckClosed('Password');
  FSettings.Password := AValue;
end;

procedure TCDConnection.SetPort(AValue: Integer);
begin
  if AValue = FSettings.Port then
    Exit;
  CheckClosed('Port');
  FSettings.Port := AValue;
end;

procedure TCDConnection.SetUserName(const AValue: String);
begin
  if AValue = FSettings.UserName then
    Exit;
  CheckClosed('UserName');
  FSettings.UserName := AValue;
end;

procedure TCDConnection.SetServer(AValue: TCDServerOptions);
begin
  CheckClosed('Server');
  FServer.Assign(AValue);
end;

procedure TCDConnection.SetSQLite(AValue: TCDSQLiteOptions);
begin
  CheckClosed('SQLite');
  FSQLite.Assign(AValue);
end;

procedure TCDConnection.SetOnLog(AValue: TCDLogEvent);
begin
  FOnLog := AValue;
  if Assigned(AValue) then
  begin
    FNative.LogEvents := [detExecute, detCommit, detRollBack];
    FNative.OnLog := @NativeLog;
  end
  else
  begin
    FNative.LogEvents := [];
    FNative.OnLog := nil;
  end;
end;

end.
