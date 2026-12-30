unit PasCraftDB;

{$mode objfpc}{$H+}

{
  Os componentes de banco de dados: TPcConnection e TPcQuery.

  Fora de uma transação, cada comando é confirmado na hora. Entre StartTransaction e Commit nada é
  confirmado, e uma transação dentro da outra vira um ponto de retorno.

  Uma conexão e as suas consultas são usadas por uma thread de cada vez.
}

interface

uses
  Classes, SysUtils, DB, sqldb, PasCraftDBDriver, PasCraftDBSQLite;

type
  TPcDatabaseKind = (dkSQLite);

  TPcConnection = class;
  TPcLogEvent = procedure(Sender: TObject; const ASQL: String) of object;

  { TPcQuery }

  TPcQuery = class(TSQLQuery)
  private
    FConnection: TPcConnection;
    procedure Bind;
    procedure Ready;
    procedure SetConnection(AValue: TPcConnection);
  protected
    procedure DoAfterOpen; override;
    procedure InternalOpen; override;
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
    procedure OpenCursor(InfoQuery: Boolean); override;
    procedure SetActive(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure ExecSQL; override;
  published
    property Connection: TPcConnection read FConnection write SetConnection;
  end;

  { TPcConnection }

  TPcConnection = class(TComponent)
  private
    FDatabase: TPcDatabaseKind;
    FDriver: TPcDriver;
    FLevel: Integer;
    FNative: TSQLConnection;
    FOnLog: TPcLogEvent;
    FQueries: TFPList;
    FSavePassword: Boolean;
    FSettings: TPcSettings;
    FSQLite: TPcSQLiteOptions;
    FTransaction: TSQLTransaction;
    FWantConnected: Boolean;
    procedure CheckClosed(const AProperty: String);
    function GetConnected: Boolean;
    procedure NativeLog(Sender: TSQLConnection; EventType: TDBEventType; const Msg: String);
    procedure SetConnected(AValue: Boolean);
    procedure SetDatabase(AValue: TPcDatabaseKind);
    procedure SetDatabaseName(const AValue: String);
    procedure SetHostName(const AValue: String);
    procedure SetOnLog(AValue: TPcLogEvent);
    procedure SetPassword(const AValue: String);
    procedure SetPort(AValue: Integer);
    procedure SetSQLite(AValue: TPcSQLiteOptions);
    procedure SetUserName(const AValue: String);
  protected
    procedure Loaded; override;
    // Confirma ou desfaz o que um comando fez fora de uma transação
    procedure EndCommand(ASucceeded: Boolean);
    // Sai sempre por exceção
    procedure Fail(E: Exception; const ASQL: String);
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
    // No designer só fica anotado: abrir a conexão ali é sempre um pedido à parte
    property Connected: Boolean read GetConnected write SetConnected default False;
    property OnLog: TPcLogEvent read FOnLog write SetOnLog;
  end;

implementation

{ TPcQuery }

constructor TPcQuery.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  // Traz tudo de uma vez e continua aberta depois do Commit, para não prender o banco
  PacketRecords := -1;
  Options := [sqoKeepOpenOnCommit];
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

procedure TPcQuery.Ready;
begin
  if FConnection = nil then
    raise EPcDatabaseError.Create(ekOption, 'Informe a conexão em Connection');
  if Trim(SQL.Text) = '' then
    raise EPcDatabaseError.Create(ekOption, 'O SQL está vazio');
  if PcHasSecondCommand(SQL.Text) then
    raise EPcDatabaseError.Create(ekSQL, 'Há mais de um comando no SQL. Execute um de cada vez',
      0, '', SQL.Text);
  FConnection.Open;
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
  try
    inherited OpenCursor(InfoQuery);
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

procedure TPcQuery.InternalOpen;
begin
  try
    inherited InternalOpen;
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

procedure TPcQuery.DoAfterOpen;
begin
  FConnection.EndCommand(True);
  inherited DoAfterOpen;
end;

procedure TPcQuery.ExecSQL;
begin
  Ready;
  try
    inherited ExecSQL;
    FConnection.EndCommand(True);
  except
    on E: Exception do
      FConnection.Fail(E, SQL.Text);
  end;
end;

{ TPcConnection }

constructor TPcConnection.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FQueries := TFPList.Create;
  FSQLite := TPcSQLiteOptions.Create;
  FDriver := TPcSQLiteDriver.Create(FSQLite);
  FTransaction := TSQLTransaction.Create(nil);
  FNative := FDriver.CreateNative(nil);
  FNative.Transaction := FTransaction;
end;

destructor TPcConnection.Destroy;
begin
  if FQueries <> nil then
    while FQueries.Count > 0 do
      TPcQuery(FQueries.Last).Connection := nil;
  if FNative <> nil then
    Close;
  FNative.Free;
  FTransaction.Free;
  FDriver.Free;
  FSQLite.Free;
  FQueries.Free;
  inherited Destroy;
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
    Translated := EPcDatabaseError.Create(EPcDatabaseError(E).Kind, E.Message,
      EPcDatabaseError(E).NativeCode, EPcDatabaseError(E).NativeMessage, EPcDatabaseError(E).SQL)
  else
    Translated := FDriver.Translate(FNative, E, ASQL);
  try
    EndCommand(False);
  except
    // O primeiro erro é o que importa
  end;
  raise Translated;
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
    FNative.Open;
    FDriver.Opened(FNative);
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
  finally
    FLevel := 0;
    FNative.Close(True);
  end;
end;

function TPcConnection.Ping: Boolean;
begin
  Result := FNative.Connected;
  if Result then
    try
      FDriver.Ping(FNative);
    except
      on EDatabaseError do
        Result := False;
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
begin
  if AValue = FDatabase then
    Exit;
  CheckClosed('Database');
  FDatabase := AValue;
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
