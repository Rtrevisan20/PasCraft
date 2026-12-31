program TesteTabela;

{$mode objfpc}{$H+}

{ Testes do TCDTable no SQLite. Os dos outros bancos ficam em TesteServidores. }

uses
  Classes, SysUtils, DB, fpcunit, testregistry, consoletestrunner, CraftDAC.Driver, CraftDAC.DB,
  CraftDAC.Table;

type

  { TTableTest }

  TTableTest = class(TTestCase)
  private
    C: TCDConnection;
    Source: TDataSource;
    Client, Order: TCDTable;
    function Count(const AWhere: String): Integer;
    procedure Fails(const AMessage: String);
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure OpensAndOrders;
    procedure Edits;
    procedure ChangesTheTable;
    procedure AnyName;
    procedure OpensAView;
    procedure FiltersInTheDatabase;
    procedure FollowsTheMaster;
    procedure TwoFieldsInTheLink;
    procedure SaysWhatIsMissing;
    procedure CachesUpdates;
    procedure FindsConflicts;
    procedure ListsTheNames;
  end;

procedure TTableTest.SetUp;
begin
  C := TCDConnection.Create(nil);
  C.DatabaseName := ':memory:';
  C.Execute('create table cliente (id integer primary key, nome varchar(60) not null)');
  C.Execute('create table pedido (id integer primary key, cliente_id integer, valor integer)');
  C.Execute('insert into cliente values (1, ''Bia''), (2, ''Ana''), (3, ''Caio'')');
  C.Execute('insert into pedido values (1, 1, 10), (2, 2, 20), (3, 2, 30)');
  Client := TCDTable.Create(nil);
  Client.Connection := C;
  Client.TableName := 'cliente';
  Source := TDataSource.Create(nil);
  Source.DataSet := Client;
  Order := TCDTable.Create(nil);
  Order.Connection := C;
  Order.TableName := 'pedido';
end;

procedure TTableTest.TearDown;
begin
  FreeAndNil(Order);
  FreeAndNil(Source);
  FreeAndNil(Client);
  FreeAndNil(C);
end;

function TTableTest.Count(const AWhere: String): Integer;
var
  Q: TCDQuery;
begin
  Q := TCDQuery.Create(nil);
  try
    Q.Connection := C;
    Q.SQL.Text := 'select count(*) from ' + AWhere;
    Q.Open;
    Result := Q.Fields[0].AsInteger;
  finally
    Q.Free;
  end;
end;

procedure TTableTest.Fails(const AMessage: String);
begin
  try
    Order.Open;
  except
    on E: ECDDatabaseError do
    begin
      AssertTrue(E.Message, Pos(AMessage, E.Message) > 0);
      Exit;
    end;
  end;
  Fail('Não falhou: ' + AMessage);
end;

procedure TTableTest.OpensAndOrders;
begin
  Client.IndexFieldNames := 'nome';
  Client.Open;
  AssertEquals(3, Client.RecordCount);
  AssertEquals('Ana', Client.FieldByName('nome').AsString);
  Client.IndexFieldNames := 'nome DESC';
  Client.First;
  AssertEquals('Caio', Client.FieldByName('nome').AsString);
end;

procedure TTableTest.Edits;
begin
  Client.Open;
  Client.Append;
  Client.FieldByName('nome').AsString := 'Davi';
  Client.Post;
  AssertEquals(4, Client.FieldByName('id').AsInteger);
  Client.Edit;
  Client.FieldByName('nome').AsString := 'Dora';
  Client.Post;
  AssertEquals(1, Count('cliente where nome = ''Dora'' and id = 4'));
  Client.Delete;
  AssertEquals(3, Count('cliente'));
end;

procedure TTableTest.ChangesTheTable;
begin
  Client.Open;
  Client.TableName := 'pedido';
  AssertFalse(Client.Active);
  Client.Open;
  AssertEquals('cliente_id', Client.Fields[1].FieldName);
end;

procedure TTableTest.AnyName;
begin
  C.Execute('create table "Meu pedido" (id integer primary key, "order" integer)');
  Order.TableName := 'Meu pedido';
  Order.Open;
  Order.AppendRecord([1, 5]);
  Order.Edit;
  Order.FieldByName('order').AsInteger := 6;
  Order.Post;
  AssertEquals(1, Count('"Meu pedido" where "order" = 6'));
  Order.TableName := '"Meu pedido"';
  Order.Open;
  AssertEquals(1, Order.RecordCount);
  Order.TableName := 'main.pedido';
  Order.Open;
  AssertEquals(3, Order.RecordCount);
end;

procedure TTableTest.OpensAView;
begin
  C.Execute('create view caros as select * from pedido where valor > 15');
  Order.TableName := 'caros';
  Order.Open;
  AssertEquals(2, Order.RecordCount);
end;

procedure TTableTest.FiltersInTheDatabase;
begin
  Order.ServerFilter := 'valor > 15';
  Order.ServerFiltered := True;
  Order.Open;
  AssertEquals(2, Order.RecordCount);
  Order.ServerFiltered := False;
  Order.Close;
  Order.Open;
  AssertEquals(3, Order.RecordCount);
end;

procedure TTableTest.FollowsTheMaster;
begin
  Order.MasterSource := Source;
  Order.MasterFields := 'id';
  Order.DetailFields := 'cliente_id';
  Client.Open;
  Order.Open;
  AssertEquals(1, Order.RecordCount);
  Client.Next;
  AssertEquals(2, Order.RecordCount);
  // O registro novo já nasce ligado ao cliente
  Order.Append;
  AssertEquals(2, Order.FieldByName('cliente_id').AsInteger);
  Order.FieldByName('valor').AsInteger := 40;
  Order.Post;
  AssertEquals(3, Count('pedido where cliente_id = 2'));
  Client.Next;
  AssertEquals(0, Order.RecordCount);
  // Com o filtro do banco junto
  Order.Close;
  Order.ServerFilter := 'valor > 25';
  Order.ServerFiltered := True;
  Client.First;
  Client.Next;
  Order.Open;
  AssertEquals(2, Order.RecordCount);
end;

procedure TTableTest.TwoFieldsInTheLink;
begin
  C.Execute('create table a (x integer, y integer, primary key (x, y))');
  C.Execute('create table b (n integer primary key, ax integer, ay integer)');
  C.Execute('insert into a values (1, 1), (1, 2)');
  C.Execute('insert into b values (1, 1, 1), (2, 1, 2), (3, 1, 2)');
  Client.TableName := 'a';
  Order.TableName := 'b';
  Order.MasterSource := Source;
  Order.MasterFields := 'x; y';
  Order.DetailFields := 'ax;ay';
  Client.IndexFieldNames := 'y';
  Client.Open;
  Order.Open;
  AssertEquals(1, Order.RecordCount);
  Client.Next;
  AssertEquals(2, Order.RecordCount);
end;

procedure TTableTest.SaysWhatIsMissing;
begin
  Order.TableName := '';
  Fails('TableName');
  Order.TableName := 'nada';
  Fails('nada');
  Order.TableName := 'pedido';
  Order.MasterSource := Source;
  Fails('Falta dizer como a tabela pedido se liga');
  Order.MasterFields := 'id';
  Fails('Falta preencher DetailFields');
  Order.MasterFields := '';
  Order.DetailFields := 'cliente_id';
  Fails('Falta preencher MasterFields');
  Order.MasterFields := 'id;nome';
  Fails('"id;nome" e "cliente_id"');
  Order.MasterFields := 'codigo';
  Client.Open;
  Fails('não tem o campo "codigo"');
  Client.Close;
  Order.MasterFields := 'código';
  Fails('código');
  Order.Connection := nil;
  Fails('Connection');
  try
    Client.Open('select 1');
    Fail('Aceitou um SQL');
  except
    on E: ECDDatabaseError do
      AssertTrue(E.Message, Pos('TCDQuery', E.Message) > 0);
  end;
end;

procedure TTableTest.CachesUpdates;
begin
  Client.CachedUpdates := True;
  Client.Open;
  Client.Edit;
  Client.FieldByName('nome').AsString := 'Zoe';
  Client.Post;
  AssertEquals(0, Count('cliente where nome = ''Zoe'''));
  Client.ApplyUpdates;
  AssertEquals(1, Count('cliente where nome = ''Zoe'''));
end;

procedure TTableTest.FindsConflicts;
begin
  Client.Open;
  C.Execute('update cliente set nome = ''Eva'' where id = 1');
  Client.Edit;
  Client.FieldByName('nome').AsString := 'Zoe';
  try
    Client.Post;
    Fail('Gravou por cima');
  except
    on E: ECDConflictError do
      AssertEquals('Eva', E.Fields[0].Theirs);
  end;
  Client.Cancel;
end;

procedure TTableTest.ListsTheNames;
var
  List: TStringList;
begin
  List := TStringList.Create;
  try
    C.GetTableNames(List);
    AssertEquals('cliente,pedido', List.CommaText);
    C.GetFieldNames('pedido', List);
    AssertEquals('id,cliente_id,valor', List.CommaText);
    AssertFalse(C.InTransaction);
  finally
    List.Free;
  end;
end;

var
  Runner: TTestRunner;

begin
  // Como em um programa da LCL: textos em UTF-8
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  RegisterTest(TTableTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
