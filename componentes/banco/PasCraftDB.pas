unit PasCraftDB;

{$mode objfpc}{$H+}

{
  Os componentes de banco de dados: TPcConnection e TPcQuery.

  Fora de uma transação, cada comando é confirmado na hora. Entre StartTransaction e Commit nada é
  confirmado, e uma transação dentro da outra vira um ponto de retorno.

  O que se muda em uma consulta vai para o banco a cada Post ou, com CachedUpdates, só em
  ApplyUpdates. Das duas formas é tudo ou nada: se um registro falhar, nenhum é gravado e todos
  continuam pendentes.

  Uma conexão e as suas consultas são usadas por uma thread de cada vez.
}

interface

uses
  Classes, SysUtils, Variants, DB, BufDataset, sqldb, PasCraftDBDriver, PasCraftDBSQLite,
  PasCraftDBServers;

type
  // dkMySQL serve também para o MariaDB
  TPcDatabaseKind = (dkSQLite, dkPostgreSQL, dkFirebird, dkMySQL);

  TPcConnection = class;
  TPcLogEvent = procedure(Sender: TObject; const ASQL: String) of object;

  // caStop não grava nada e gera EPcConflictError. caKeepMine grava por cima.
  // caKeepTheirs desiste da minha mudança e fica com o que está no banco.
  TPcConflictAction = (caStop, caKeepMine, caKeepTheirs);
  TPcConflictEvent = procedure(Sender: TObject; AConflict: EPcConflictError;
    var AAction: TPcConflictAction) of object;

  { TPcQuery }

  TPcQuery = class(TSQLQuery)
  private
    FCachedUpdates, FDetectConflicts, FSaved, FWantActive: Boolean;
    {$IF FPC_FULLVERSION < 30204}
    FFailure: Exception;
    {$ENDIF}
    FConnection: TPcConnection;
    // As chaves que o banco deu nesta gravação
    FGenerated: array of Variant;
    FOnConflict: TPcConflictEvent;
    // A chave que o banco preenche sozinho: um só campo, inteiro
    function KeyField: TField;
    // Diz se ainda é preciso gravar
    function CheckConflict(AKind: TUpdateKind): Boolean;
    procedure ForgetGenerated;
    // As consultas que o SQLdb cria para gravar são desta classe, mas não têm Connection
    function IsInternal: Boolean;
    procedure TakeTheirs(ACurrent: TDataSet);
    procedure Bind;
    procedure Ready;
    procedure SetConnection(AValue: TPcConnection);
  protected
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
    procedure SetMasterSource(AValue: TDataSource);
    procedure DoAfterDelete; override;
    procedure DoAfterOpen; override;
    procedure DoAfterPost; override;
    procedure InternalOpen; override;
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
    procedure OpenCursor(InfoQuery: Boolean); override;
    procedure SetActive(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure ExecSQL; override;
    // Grava tudo o que está pendente, ou nada
    procedure ApplyUpdates(MaxErrors: Integer); override;
  published
    { No designer a escolha só fica guardada: a consulta abre com o programa. }
    property Active: Boolean read GetActive write ChooseActive default False;
    // Ligado, as mudanças esperam por ApplyUpdates; desligado, cada Post e Delete já grava
    property CachedUpdates: Boolean read FCachedUpdates write FCachedUpdates default False;
    // Desligado, quem grava por último vence, sem aviso
    property DetectConflicts: Boolean read FDetectConflicts write FDetectConflicts default True;
    property OnConflict: TPcConflictEvent read FOnConflict write FOnConflict;
    property Connection: TPcConnection read FConnection write SetConnection;
    { Só para uma consulta de detalhe: os parâmetros do SQL vêm do registro atual da principal.
      Para mostrar esta consulta em uma grade, use DataSet do TDataSource. }
    property MasterSource: TDataSource read GetMasterSource write SetMasterSource;
    // O mesmo que MasterSource, com o nome que se confunde com a ligação da grade. O designer não
    // mostra, e o formulário só guarda o outro.
    property DataSource stored False;
  end;

  { TPcConnection }

  TPcConnection = class(TComponent)
  private
    FDatabase: TPcDatabaseKind;
    FDriver: TPcDriver;
    FLevel: Integer;
    FNative: TSQLConnection;
    FOnConnectionLost: TNotifyEvent;
    FOnLog: TPcLogEvent;
    FQueries: TFPList;
    FSavePassword: Boolean;
    FServer: TPcServerOptions;
    FSettings: TPcSettings;
    FSQLite: TPcSQLiteOptions;
    FTransaction: TSQLTransaction;
    FWantConnected: Boolean;
    procedure CheckClosed(const AProperty: String);
    procedure CreateDriver;
    procedure FreeDriver;
    function GetConnected: Boolean;
    procedure NativeLog(Sender: TSQLConnection; EventType: TDBEventType; const Msg: String);
    procedure SetConnected(AValue: Boolean);
    procedure SetDatabase(AValue: TPcDatabaseKind);
    procedure SetDatabaseName(const AValue: String);
    procedure SetHostName(const AValue: String);
    procedure SetOnLog(AValue: TPcLogEvent);
    procedure SetPassword(const AValue: String);
    procedure SetPort(AValue: Integer);
    procedure SetServer(AValue: TPcServerOptions);
    procedure SetSQLite(AValue: TPcSQLiteOptions);
    procedure SetUserName(const AValue: String);
  protected
    procedure Loaded; override;
    // Confirma ou desfaz o que um comando fez fora de uma transação
    procedure EndCommand(ASucceeded: Boolean);
    // Sai sempre por exceção
    procedure Fail(E: Exception; const ASQL: String);
    function QuoteName(const AName: String): String;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure Open;
    // Desfaz a transação que estiver aberta. Nunca confirma sozinho.
    procedure Close;
    // Pergunta ao banco se ele ainda responde
    function Ping: Boolean;
    // Executa um comando e devolve quantos registros ele mudou
    function Execute(const ASQL: String): Integer;
    procedure StartTransaction;
    procedure Commit;
    procedure Rollback;
    function InTransaction: Boolean;
    // 0 fora de uma transação, 1 dentro dela, 2 ou mais nos pontos de retorno
    property TransactionLevel: Integer read FLevel;
  published
    property Database: TPcDatabaseKind read FDatabase write SetDatabase default dkSQLite;
    property DatabaseName: String read FSettings.DatabaseName write SetDatabaseName;
    property HostName: String read FSettings.HostName write SetHostName;
    property Port: Integer read FSettings.Port write SetPort default 0;
    property UserName: String read FSettings.UserName write SetUserName;
    // Só vai para o formulário com SavePassword ligado, e em texto aberto
    property Password: String read FSettings.Password write SetPassword stored FSavePassword;
    property SavePassword: Boolean read FSavePassword write FSavePassword default False;
    property SQLite: TPcSQLiteOptions read FSQLite write SetSQLite;
    // Para PostgreSQL, Firebird e MySQL
    property Server: TPcServerOptions read FServer write SetServer;
    // No designer só fica anotado: abrir a conexão ali é sempre um pedido à parte
    property Connected: Boolean read GetConnected write SetConnected default False;
    // O servidor parou de responder. Feche e abra de novo para voltar a usar.
    property OnConnectionLost: TNotifyEvent read FOnConnectionLost write FOnConnectionLost;
    property OnLog: TPcLogEvent read FOnLog write SetOnLog;
  end;

implementation

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele.
// Um método que outra classe ou um evento define nem sempre usa todos os parâmetros
{$WARN 5024 OFF}

{ TPcQuery }

constructor TPcQuery.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  // Traz tudo de uma vez e continua aberta depois do Commit, para não prender o banco
  PacketRecords := -1;
  Options := [sqoKeepOpenOnCommit];
  FDetectConflicts := True;
end;

destructor TPcQuery.Destroy;
begin
  SetConnection(nil);
  inherited Destroy;
end;

procedure TPcQuery.Bind;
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

procedure TPcQuery.SetConnection(AValue: TPcConnection);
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

procedure TPcQuery.Notification(AComponent: TComponent; Operation: TOperation);
begin
  inherited Notification(AComponent, Operation);
  if (Operation = opRemove) and (AComponent = FConnection) then
    SetConnection(nil);
end;

function TPcQuery.IsInternal: Boolean;
begin
  Result := (FConnection = nil) and (Database <> nil);
end;

procedure TPcQuery.Ready;
begin
  if IsInternal then
    Exit;
  if FConnection = nil then
    raise EPcDatabaseError.Create(ekOption, 'Informe a conexão em Connection');
  if Trim(SQL.Text) = '' then
    raise EPcDatabaseError.Create(ekOption, 'O SQL está vazio');
  if PcHasSecondCommand(SQL.Text, FConnection.FDriver.BackslashEscapes) then
    raise EPcDatabaseError.Create(ekSQL, 'Há mais de um comando no SQL. Execute um de cada vez',
      0, '', SQL.Text);
  FConnection.Open;
end;

function TPcQuery.GetMasterSource: TDataSource;
begin
  Result := DataSource;
end;

procedure TPcQuery.SetMasterSource(AValue: TDataSource);
begin
  DataSource := AValue;
end;

procedure TPcQuery.ChooseActive(AValue: Boolean);
begin
  // Fora de SetActive, que também é chamado ao trocar a conexão e perderia a escolha
  if csDesigning in ComponentState then
    FWantActive := AValue
  else
    SetActive(AValue);
end;

function TPcQuery.GetActive: Boolean;
begin
  if csDesigning in ComponentState then
    Result := FWantActive
  else
    Result := inherited Active;
end;

procedure TPcQuery.SetActive(Value: Boolean);
begin
  // Abrir o formulário no designer não pode sair consultando o banco
  if Value and (csDesigning in ComponentState) then
    Exit;
  if Value and not Active and not (csLoading in ComponentState) then
    Ready;
  inherited SetActive(Value);
end;

procedure TPcQuery.OpenCursor(InfoQuery: Boolean);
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

procedure TPcQuery.InternalOpen;
begin
  if IsInternal then
  begin
    inherited InternalOpen;
    Exit;
  end;
  try
    inherited InternalOpen;
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

procedure TPcQuery.DoAfterOpen;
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

procedure TPcQuery.ExecSQL;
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

procedure TPcQuery.DoAfterPost;
begin
  if not FCachedUpdates then
    ApplyUpdates(0);
  inherited DoAfterPost;
end;

procedure TPcQuery.DoAfterDelete;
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

procedure TPcQuery.ApplyUpdates(MaxErrors: Integer);
begin
  if MaxErrors <> 0 then
    raise EPcDatabaseError.Create(ekOption, 'A gravação é sempre tudo ou nada: use ApplyUpdates sem número');
  if Assigned(OnUpdateError) then
    raise EPcDatabaseError.Create(ekOption,
      'OnUpdateError não é usado aqui. Use OnConflict, ou trate o erro de ApplyUpdates');
  CheckBrowseMode;
  if ChangeCount = 0 then
    Exit;
  FGenerated := nil;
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
        if (E is EUpdateError) and (EUpdateError(E).OriginalException is EPcDatabaseError) then
          raise EPcDatabaseError(EUpdateError(E).OriginalException).Copy;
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
  end;
  // A chave que o banco deu e o valor que outra pessoa gravou mudaram sem a tela saber
  DataEvent(deDataSetChange, 0);
end;

{$IF FPC_FULLVERSION >= 30204}
function TPcQuery.ApplyRecUpdateEx(UpdateKind: TUpdateKind): TApplyRecUpdateResult;
begin
  if FSaved then
  begin
    Result := Default(TApplyRecUpdateResult);
    Result.Response := rrApply;
    Exit;
  end;
  Result := inherited ApplyRecUpdateEx(UpdateKind);
  // Com rrApply os valores antigos seriam apagados já, e um erro mais à frente os perderia
  if Result.Response = rrApply then
    Result.Response := rrSkip;
end;

procedure TPcQuery.ApplyRecUpdate(UpdateKind: TUpdateKind);
begin
  SaveRecord(UpdateKind);
end;
{$ELSE}
type
  // No FPC 3.2.2 só um erro deixa pular um registro sem apagar os valores antigos dele
  EPcSaved = class(EDatabaseError);

procedure TPcQuery.ApplyRecUpdate(UpdateKind: TUpdateKind);
begin
  if FSaved then
    Exit;
  SaveRecord(UpdateKind);
  raise EPcSaved.Create('Registro gravado');
end;

procedure TPcQuery.KeepOldValues(Sender: TObject; DataSet: TCustomBufDataset; E: EUpdateError;
  UpdateKind: TUpdateKind; var Response: TResolverResponse);
begin
  if E.OriginalException is EPcSaved then
  begin
    Response := rrSkip;
    Exit;
  end;
  Response := rrAbort;
  // O SQLdb libera E logo depois daqui
  if E.OriginalException is EPcDatabaseError then
    FFailure := EPcDatabaseError(E.OriginalException).Copy
  else
    FFailure := EDatabaseError.Create(E.OriginalException.Message);
end;
{$ENDIF}

function TPcQuery.KeyField: TField;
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

procedure TPcQuery.SaveRecord(UpdateKind: TUpdateKind);
var
  Generated: Boolean;
  Key: TField;
  Saved: TDataSetState;
begin
  try
    if (UpdateKind <> ukInsert) and not CheckConflict(UpdateKind) then
      Exit;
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
  except
    on E: EPcDatabaseError do
      raise;
    on E: EDatabaseError do
      raise FConnection.FDriver.Translate(FConnection.FNative, E, '');
  end;
end;

procedure TPcQuery.ForgetGenerated;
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

function TPcQuery.CheckConflict(AKind: TUpdateKind): Boolean;
var
  Action: TPcConflictAction;
  Conflict: EPcConflictError;
  Current: TPcQuery;
  F, Theirs: TField;
  Differences: TPcFieldConflicts;
  I: Integer;
  Where: String;
begin
  Result := True;
  // Com o comando escrito à mão, quem confere é ele
  if ((AKind = ukModify) and (Trim(UpdateSQL.Text) <> ''))
    or ((AKind = ukDelete) and (Trim(DeleteSQL.Text) <> '')) then
    Exit;
  Where := '';
  for I := 0 to Fields.Count - 1 do
    if pfInKey in Fields[I].ProviderFlags then
    begin
      if Where <> '' then
        Where := Where + ' and ';
      Where := Where + FConnection.QuoteName(Fields[I].FieldName) + ' = :K' + IntToStr(I);
    end;
  if Where = '' then
    raise EPcDatabaseError.Create(ekOption, 'A consulta não traz a chave primária de ' + TableName
      + ', e sem ela a mudança poderia atingir outros registros');

  Current := TPcQuery.Create(nil);
  try
    Current.Connection := FConnection;
    Current.SQL.Text := 'select * from ' + TableName + ' where ' + Where
      + FConnection.FDriver.LockClause;
    for I := 0 to Fields.Count - 1 do
      if pfInKey in Fields[I].ProviderFlags then
      begin
        Current.ParamByName('K' + IntToStr(I)).DataType := Fields[I].DataType;
        Current.ParamByName('K' + IntToStr(I)).Value := Fields[I].OldValue;
      end;
    Current.Open;
    if Current.RecordCount > 1 then
      raise EPcDatabaseError.Create(ekOption, 'A consulta traz só uma parte da chave primária de '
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

    Conflict := EPcConflictError.Create(TableName, Differences, Current.RecordCount = 0);
    Action := caStop;
    try
      if Assigned(FOnConflict) then
        FOnConflict(Self, Conflict, Action);
      // Um registro que não existe mais não tem como ser mudado
      if (Action = caStop) or (Conflict.RecordDeleted and (AKind = ukModify)) then
        raise Conflict;
    except
      if ExceptObject <> Conflict then
        Conflict.Free;
      raise;
    end;
    Result := (Action = caKeepMine) and not Conflict.RecordDeleted;
    if (Action = caKeepTheirs) and (AKind = ukModify) then
      TakeTheirs(Current);
    Conflict.Free;
  finally
    Current.Free;
  end;
end;

procedure TPcQuery.TakeTheirs(ACurrent: TDataSet);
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

{ TPcConnection }

constructor TPcConnection.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FQueries := TFPList.Create;
  FSQLite := TPcSQLiteOptions.Create;
  FServer := TPcServerOptions.Create;
  CreateDriver;
end;

destructor TPcConnection.Destroy;
begin
  if FQueries <> nil then
    while FQueries.Count > 0 do
      TPcQuery(FQueries.Last).Connection := nil;
  if FNative <> nil then
    Close;
  FreeDriver;
  FServer.Free;
  FSQLite.Free;
  FQueries.Free;
  inherited Destroy;
end;

procedure TPcConnection.CreateDriver;
begin
  case FDatabase of
    dkSQLite: FDriver := TPcSQLiteDriver.Create(FSQLite);
    dkPostgreSQL: FDriver := TPcPostgreSQLDriver.Create(FServer);
    dkFirebird: FDriver := TPcFirebirdDriver.Create(FServer);
    dkMySQL: FDriver := TPcMySQLDriver.Create(FServer);
  end;
  FTransaction := TSQLTransaction.Create(nil);
  FNative := FDriver.CreateNative(nil);
  FNative.Transaction := FTransaction;
  SetOnLog(FOnLog);
end;

procedure TPcConnection.FreeDriver;
begin
  FreeAndNil(FNative);
  FreeAndNil(FTransaction);
  FreeAndNil(FDriver);
end;

procedure TPcConnection.Loaded;
begin
  inherited Loaded;
  if FWantConnected and not (csDesigning in ComponentState) then
    Open;
end;

procedure TPcConnection.CheckClosed(const AProperty: String);
begin
  if FNative.Connected then
    raise EPcDatabaseError.Create(ekOption, 'Feche a conexão antes de mudar ' + AProperty);
end;

procedure TPcConnection.Fail(E: Exception; const ASQL: String);
var
  Translated: EPcDatabaseError;
begin
  // A tradução pergunta ao banco qual foi o erro, então vem antes de desfazer
  if E is EPcDatabaseError then
    Translated := EPcDatabaseError(E).Copy
  else
    Translated := FDriver.Translate(FNative, E, ASQL);
  if not FNative.Connected and (FSettings.Password = '') and PcPasswordRefused(Translated) then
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

function TPcConnection.QuoteName(const AName: String): String;
begin
  Result := FNative.FieldNameQuoteChars[0] + AName + FNative.FieldNameQuoteChars[1];
end;

procedure TPcConnection.EndCommand(ASucceeded: Boolean);
begin
  if (FLevel > 0) or not FTransaction.Active then
    Exit;
  if ASucceeded then
    FTransaction.Commit
  else
    FTransaction.Rollback;
end;

procedure TPcConnection.Open;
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

procedure TPcConnection.Close;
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

function TPcConnection.Ping: Boolean;
var
  Query: TPcQuery;
begin
  if not FNative.Connected then
    Exit(False);
  Result := True;
  Query := TPcQuery.Create(nil);
  try
    Query.Connection := Self;
    Query.SQL.Text := FDriver.PingSQL;
    try
      Query.Open;
    except
      // Outro erro qualquer ainda é uma resposta
      on E: EPcDatabaseError do
        Result := E.Kind <> ekConnection;
    end;
  finally
    Query.Free;
  end;
end;

function TPcConnection.Execute(const ASQL: String): Integer;
var
  Query: TPcQuery;
begin
  Query := TPcQuery.Create(nil);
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

procedure TPcConnection.StartTransaction;
begin
  Open;
  try
    if FLevel = 0 then
      FTransaction.StartTransaction
    else
      FNative.ExecuteDirect('SAVEPOINT pascraft_' + IntToStr(FLevel), FTransaction);
  except
    on E: Exception do
      Fail(E, '');
  end;
  Inc(FLevel);
end;

procedure TPcConnection.Commit;
begin
  if FLevel = 0 then
    raise EPcDatabaseError.Create(ekTransaction, 'Não há transação para confirmar');
  try
    if FLevel = 1 then
      FTransaction.Commit
    else
      FNative.ExecuteDirect('RELEASE SAVEPOINT pascraft_' + IntToStr(FLevel - 1), FTransaction);
  except
    // A transação continua aberta: dá para corrigir e tentar de novo, ou desfazer
    on E: Exception do
      Fail(E, '');
  end;
  Dec(FLevel);
end;

procedure TPcConnection.Rollback;
var
  Point: String;
begin
  if FLevel = 0 then
    raise EPcDatabaseError.Create(ekTransaction, 'Não há transação para desfazer');
  try
    if FLevel = 1 then
      FTransaction.Rollback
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

function TPcConnection.InTransaction: Boolean;
begin
  Result := FLevel > 0;
end;

procedure TPcConnection.NativeLog(Sender: TSQLConnection; EventType: TDBEventType;
  const Msg: String);
begin
  if Assigned(FOnLog) then
    FOnLog(Self, Msg);
end;

function TPcConnection.GetConnected: Boolean;
begin
  if [csDesigning, csLoading] * ComponentState <> [] then
    Result := FWantConnected
  else
    Result := FNative.Connected;
end;

procedure TPcConnection.SetConnected(AValue: Boolean);
begin
  if [csDesigning, csLoading] * ComponentState <> [] then
    FWantConnected := AValue
  else if AValue then
    Open
  else
    Close;
end;

procedure TPcConnection.SetDatabase(AValue: TPcDatabaseKind);
var
  I: Integer;
begin
  if AValue = FDatabase then
    Exit;
  CheckClosed('Database');
  FDatabase := AValue;
  for I := 0 to FQueries.Count - 1 do
  begin
    TPcQuery(FQueries[I]).Database := nil;
    TPcQuery(FQueries[I]).Transaction := nil;
  end;
  FreeDriver;
  CreateDriver;
  for I := 0 to FQueries.Count - 1 do
    TPcQuery(FQueries[I]).Bind;
end;

procedure TPcConnection.SetDatabaseName(const AValue: String);
begin
  if AValue = FSettings.DatabaseName then
    Exit;
  CheckClosed('DatabaseName');
  FSettings.DatabaseName := AValue;
end;

procedure TPcConnection.SetHostName(const AValue: String);
begin
  if AValue = FSettings.HostName then
    Exit;
  CheckClosed('HostName');
  FSettings.HostName := AValue;
end;

procedure TPcConnection.SetPassword(const AValue: String);
begin
  if AValue = FSettings.Password then
    Exit;
  CheckClosed('Password');
  FSettings.Password := AValue;
end;

procedure TPcConnection.SetPort(AValue: Integer);
begin
  if AValue = FSettings.Port then
    Exit;
  CheckClosed('Port');
  FSettings.Port := AValue;
end;

procedure TPcConnection.SetUserName(const AValue: String);
begin
  if AValue = FSettings.UserName then
    Exit;
  CheckClosed('UserName');
  FSettings.UserName := AValue;
end;

procedure TPcConnection.SetServer(AValue: TPcServerOptions);
begin
  CheckClosed('Server');
  FServer.Assign(AValue);
end;

procedure TPcConnection.SetSQLite(AValue: TPcSQLiteOptions);
begin
  CheckClosed('SQLite');
  FSQLite.Assign(AValue);
end;

procedure TPcConnection.SetOnLog(AValue: TPcLogEvent);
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
