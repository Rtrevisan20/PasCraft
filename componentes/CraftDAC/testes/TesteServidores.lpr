program TesteServidores;

{$mode objfpc}{$H+}

{
  A mesma bateria no PostgreSQL, no Firebird e no MariaDB. Cada um só roda se a sua variável existir:

    PASCRAFT_PG, PASCRAFT_FB, PASCRAFT_MY = servidor;porta;banco;usuário;senha;DLL

  Use um banco só para isto: os testes apagam e criam as tabelas pc_cidade, pc_pessoa e pc_misto.
}

uses
  Classes, SysUtils, Variants, DB, fpcunit, testregistry, consoletestrunner, CraftDAC.Driver,
  CraftDAC.DB, CraftDAC.MemTable, CraftDAC.Monitor, CraftDAC.Script, CraftDAC.Table;

type

  { TServerTest }

  TServerTest = class(TTestCase)
  private
    FLost: Integer;
    C, Other: TCDConnection;
    Q: TCDQuery;
    procedure Drop(const ATable: String);
    procedure Fails(AKind: TCDErrorKind; const ASQL: String);
    procedure KeepGoing(Sender: TObject; const ACommand: TCDCommand; AError: ECDDatabaseError;
      var AContinue: Boolean);
    procedure Lost(Sender: TObject);
    procedure OpenCities;
    function RunScript(const ASQL: String; AContinue: Boolean = False): Integer;
    procedure Setup(AConnection: TCDConnection);
    function Value(const ASQL: String): String;
  protected
    class function Variable: String; virtual; abstract;
    class function Kind: TCDDatabaseKind; virtual; abstract;
    class function KeyType: String; virtual; abstract;
    class function MixedColumns: String; virtual; abstract;
    // Cria pc_script com dois registros, com o que é próprio dos scripts deste banco
    class function Script: String; virtual; abstract;
    // Derruba a conexão de C, visto de fora
    procedure Kill; virtual; abstract;
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure OpensAndPings;
    procedure WrongPassword;
    procedure PasswordWithQuotes;
    procedure WrongPort;
    procedure EachErrorHasItsKind;
    procedure AnErrorDoesNotSpoilTheConnection;
    procedure CommandsAreSavedAtOnce;
    procedure NestedTransactions;
    procedure ClosingUndoesTheTransaction;
    procedure EditsAndGetsTheKey;
    procedure SavesOnlyWhatChanged;
    procedure AllOrNothing;
    procedure ConflictsAreFound;
    procedure DeletedByOther;
    procedure TypesComeBackTheSame;
    procedure SameValueIsNotAConflict;
    procedure BusyRecord;
    procedure LostConnection;
    procedure QueryStaysOpen;
    procedure MasterAndDetail;
    procedure ManyRecords;
    procedure RunsAScript;
    procedure AScriptIsAllOrNothing;
    procedure AScriptCanContinue;
    procedure OpensATable;
    procedure ATableWithMixedCase;
    procedure MasterAndDetailTables;
    procedure ValuesInTheCall;
    procedure FieldsOfTheForm;
    procedure SavesTheChangesOfAMemoryTable;
    procedure SavesAnOrderWithItsItems;
    procedure ShowsTheCommands;
  end;

  { TPostgreSQLTest }

  TPostgreSQLTest = class(TServerTest)
  protected
    class function Variable: String; override;
    class function Kind: TCDDatabaseKind; override;
    class function KeyType: String; override;
    class function MixedColumns: String; override;
    class function Script: String; override;
    procedure Kill; override;
  published
    procedure OpenQueriesShareOneConnection;
    procedure ColumnsTheDatabaseFills;
  end;

  { TFirebirdTest }

  TFirebirdTest = class(TServerTest)
  protected
    class function Variable: String; override;
    class function Kind: TCDDatabaseKind; override;
    class function KeyType: String; override;
    class function MixedColumns: String; override;
    class function Script: String; override;
    procedure Kill; override;
  end;

  { TMySQLTest }

  TMySQLTest = class(TServerTest)
  protected
    class function Variable: String; override;
    class function Kind: TCDDatabaseKind; override;
    class function KeyType: String; override;
    class function MixedColumns: String; override;
    class function Script: String; override;
    procedure Kill; override;
  end;

{ TServerTest }

procedure TServerTest.Setup(AConnection: TCDConnection);
var
  Parts: TStringArray;
begin
  Parts := GetEnvironmentVariable(Variable).Split([';']);
  AConnection.Database := Kind;
  AConnection.HostName := Parts[0];
  AConnection.Port := StrToInt(Parts[1]);
  AConnection.DatabaseName := Parts[2];
  AConnection.UserName := Parts[3];
  AConnection.Password := Parts[4];
  AConnection.Server.LibraryFile := Parts[5];
  AConnection.Server.LockTimeout := 1;
end;

procedure TServerTest.Drop(const ATable: String);
begin
  try
    C.Execute('drop table ' + ATable);
  except
    on E: ECDDatabaseError do
      if E.Kind <> ekSQL then
        raise;
  end;
end;

procedure TServerTest.SetUp;
begin
  FLost := 0;
  C := TCDConnection.Create(nil);
  Setup(C);
  Other := TCDConnection.Create(nil);
  Setup(Other);
  Q := TCDQuery.Create(nil);
  Q.Connection := C;
  Drop('pc_item');
  Drop('pc_pessoa');
  Drop('pc_misto');
  Drop('pc_numero');
  Drop('pc_cidade');
  C.Execute('create table pc_cidade (id ' + KeyType + ' primary key, nome varchar(60) not null unique)');
  C.Execute('create table pc_pessoa (id integer not null primary key, idade integer check (idade >= 0), '
    + 'cidade integer, foreign key (cidade) references pc_cidade (id))');
  C.Execute('insert into pc_cidade (nome) values (''Natal'')');
  C.Execute('insert into pc_cidade (nome) values (''Recife'')');
  C.Execute('insert into pc_cidade (nome) values (''Belem'')');
end;

procedure TServerTest.TearDown;
begin
  FreeAndNil(Q);
  FreeAndNil(C);
  FreeAndNil(Other);
end;

function TServerTest.Value(const ASQL: String): String;
var
  V: TCDQuery;
begin
  V := TCDQuery.Create(nil);
  try
    V.Connection := C;
    V.SQL.Text := ASQL;
    V.Open;
    Result := V.Fields[0].AsString;
  finally
    V.Free;
  end;
end;

procedure TServerTest.Fails(AKind: TCDErrorKind; const ASQL: String);
begin
  try
    C.Execute(ASQL);
  except
    on E: ECDDatabaseError do
    begin
      AssertEquals(ASQL + ' -> ' + IntToStr(E.NativeCode) + ' ' + E.SQLState + ' ' + E.Message,
        Ord(AKind), Ord(E.Kind));
      Exit;
    end;
  end;
  Fail('devia falhar: ' + ASQL);
end;

procedure TServerTest.KeepGoing(Sender: TObject; const ACommand: TCDCommand;
  AError: ECDDatabaseError; var AContinue: Boolean);
begin
  AContinue := True;
end;

function TServerTest.RunScript(const ASQL: String; AContinue: Boolean): Integer;
var
  S: TCDScript;
begin
  S := TCDScript.Create(nil);
  try
    S.Connection := C;
    S.SQL.Text := ASQL;
    if AContinue then
      S.OnError := @KeepGoing;
    Result := S.Execute;
  finally
    S.Free;
  end;
end;

procedure TServerTest.RunsAScript;
begin
  Drop('pc_script');
  AssertTrue(RunScript(Script) > 3);
  AssertFalse(C.InTransaction);
  AssertEquals('2', Value('select count(*) from pc_script'));
  // De outra conexão: foi mesmo confirmado
  C.Close;
  AssertEquals('2', Value('select count(*) from pc_script where nome = ''a;b'''));
  RunScript('drop table pc_script;');
end;

procedure TServerTest.AScriptIsAllOrNothing;
begin
  try
    RunScript('insert into pc_cidade (nome) values (''Olinda'');'#10
      + 'insert into pc_cidade (nome) values (''Natal'');');
    Fail('Não falhou');
  except
    on E: ECDDatabaseError do
    begin
      AssertTrue(E.Message, E.Kind = ekUniqueKey);
      AssertTrue(E.Message, Pos('Linha 2: ', E.Message) = 1);
    end;
  end;
  AssertFalse(C.InTransaction);
  AssertEquals('3', Value('select count(*) from pc_cidade'));
end;

procedure TServerTest.AScriptCanContinue;
begin
  AssertEquals(2, RunScript('insert into pc_cidade (nome) values (''Olinda'');'
    + 'insert into pc_cidade (nome) values (''Natal''); nada disso;'
    + 'insert into pc_cidade (nome) values (''Caruaru'');', True));
  C.Close;
  AssertEquals('5', Value('select count(*) from pc_cidade'));
end;

procedure TServerTest.OpensATable;
var
  Name: String;
  T: TCDTable;
begin
  T := TCDTable.Create(nil);
  try
    T.Connection := C;
    // Sem aspas no banco, vale de qualquer jeito, menos no MySQL do Linux
    for Name in TStringArray.Create('pc_cidade', 'PC_CIDADE', 'Pc_Cidade') do
    begin
      if (Kind = dkMySQL) and (Name <> 'pc_cidade') then
        Continue;
      T.TableName := Name;
      T.Open;
      AssertEquals(Name, 3, T.RecordCount);
    end;
    T.Append;
    T.FieldByName('nome').AsString := 'Olinda';
    T.Post;
    AssertTrue('chave', T.FieldByName('id').AsInteger > 0);
    T.Edit;
    T.FieldByName('nome').AsString := 'Paulista';
    T.Post;
    AssertEquals('1', Value('select count(*) from pc_cidade where nome = ''Paulista'''));
    T.Delete;
    AssertEquals('3', Value('select count(*) from pc_cidade'));
    T.Close;
    T.ServerFilter := 'nome = ''Natal''';
    T.ServerFiltered := True;
    T.Open;
    AssertEquals(1, T.RecordCount);
  finally
    T.Free;
  end;
end;

procedure TServerTest.ATableWithMixedCase;
var
  Name: String;
  T: TCDTable;
begin
  Name := C.QuoteName('Pc Misto');
  Drop(Name);
  C.Execute('create table ' + Name + ' (' + C.QuoteName('Id') + ' integer not null primary key, '
    + C.QuoteName('Order') + ' varchar(20))');
  T := TCDTable.Create(nil);
  try
    T.Connection := C;
    T.TableName := 'Pc Misto';
    T.Open;
    T.AppendRecord([1, 'um']);
    T.Edit;
    T.FieldByName('Order').AsString := 'dois';
    T.Post;
    AssertEquals('dois', Value('select ' + C.QuoteName('Order') + ' from ' + Name));
    T.Close;
    T.TableName := 'pc_nada';
    try
      T.Open;
      Fail('Abriu');
    except
      on E: ECDDatabaseError do
        AssertTrue(E.Message, E.Kind = ekSQL);
    end;
  finally
    T.Free;
    C.Close;
    Drop(Name);
  end;
end;

procedure TServerTest.MasterAndDetailTables;
var
  Detail, Master: TCDTable;
  Source: TDataSource;
begin
  C.Execute('insert into pc_pessoa (id, idade, cidade) select 10, 20, id from pc_cidade where nome = ''Natal''');
  C.Execute('insert into pc_pessoa (id, idade, cidade) select 11, 30, id from pc_cidade where nome = ''Recife''');
  C.Execute('insert into pc_pessoa (id, idade, cidade) select 12, 40, id from pc_cidade where nome = ''Recife''');
  Master := TCDTable.Create(nil);
  Detail := TCDTable.Create(Master);
  Source := TDataSource.Create(Master);
  try
    Master.Connection := C;
    Master.TableName := 'pc_cidade';
    Source.DataSet := Master;
    Detail.Connection := C;
    Detail.TableName := 'pc_pessoa';
    Detail.MasterSource := Source;
    Detail.MasterFields := 'id';
    Detail.DetailFields := 'cidade';
    Master.Open;
    Detail.Open;
    AssertTrue(Master.Locate('nome', 'Natal', []));
    AssertEquals(1, Detail.RecordCount);
    AssertTrue(Master.Locate('nome', 'Recife', []));
    AssertEquals(2, Detail.RecordCount);
    Detail.Append;
    Detail.FieldByName('id').AsInteger := 13;
    Detail.Post;
    AssertEquals('3', Value('select count(*) from pc_pessoa p join pc_cidade c on c.id = p.cidade where c.nome = ''Recife'''));
  finally
    Master.Free;
  end;
end;

procedure TServerTest.ValuesInTheCall;
var
  Big: Int64;
  Day: TDateTime;
begin
  Big := 9007199254740993;
  Day := EncodeDate(2026, 12, 31) + EncodeTime(14, 30, 0, 0);
  C.Execute('create table pc_misto (id integer not null primary key, ' + MixedColumns + ')');
  AssertEquals(1, C.Execute('insert into pc_misto (id, g, f, n, d, dt, t, v) values (:id, :g, :f, :n, :d, :dt, :t, :v)',
    [1, Big, 0.5, 12.5, EncodeDate(2026, 12, 31), Day, 'texto', 'd''água; :x']));
  // Tudo nulo, menos a chave, e um inteiro em um campo com decimais
  AssertEquals(1, C.Execute('insert into pc_misto (id, g, f, n, d, dt, t, v) values (:id, :g, :f, :n, :d, :dt, :t, :v)',
    [2, Null, Null, 3, Null, Null, Null, Null]));
  Q.Open('select * from pc_misto where v = :v and n > :n and dt = :dt and d <= :d', ['d''água; :x', 12, Day, Day]);
  AssertEquals(1, Q.RecordCount);
  AssertEquals(Big, Q.FieldByName('g').AsLargeInt);
  AssertEquals(12.5, Q.FieldByName('n').AsFloat);
  AssertEquals(Trunc(Day), Trunc(Q.FieldByName('d').AsDateTime));
  Q.Open('select * from pc_misto where id = :id', [2]);
  AssertTrue(Q.FieldByName('g').IsNull and Q.FieldByName('v').IsNull);
  AssertEquals(3.0, Q.FieldByName('n').AsFloat);
  AssertEquals(2, Q.ExecSQL('update pc_misto set f = :f', [1.25]));
  AssertEquals(1, Q.ExecSQL('delete from pc_misto where id = :id', [2]));
end;

procedure TServerTest.ShowsTheCommands;
var
  M: TCDMonitor;

  procedure Expect(const AText: String);
  begin
    AssertEquals(M.Lines.Text, 1, M.Lines.Count);
    AssertTrue(M.Lines[0], Pos(AText, M.Lines[0]) > 0);
    M.Clear;
  end;

begin
  M := TCDMonitor.Create(nil);
  try
    M.Connection := C;
    Q.Open('select * from pc_cidade where id > :n order by id', [1]);
    Expect('2 registros  select * from pc_cidade where id > :n order by id  [n=1]');
    Q.Edit;
    Q.FieldByName('nome').AsString := 'São Luís';
    Q.Post;
    M.Clear;
    C.Execute('update pc_cidade set nome = :a where id = :b', ['Açu', 1]);
    Expect('1 registro  update pc_cidade set nome = :a where id = :b  [a=''Açu'', b=1]');
    C.StartTransaction;
    C.Execute('delete from pc_cidade');
    C.Rollback;
    AssertEquals(M.Lines.Text, 3, M.Lines.Count);
    AssertTrue(M.Lines[1], Pos('3 registros  delete from pc_cidade', M.Lines[1]) > 0);
    M.Clear;
    try
      C.Execute('select nada from pc_cidade');
      Fail('Aceitou');
    except
      on E: ECDDatabaseError do ;
    end;
    AssertEquals(M.Lines.Text, 1, M.Lines.Count);
    AssertTrue(M.Lines[0], Pos('select nada from pc_cidade  ERRO: ', M.Lines[0]) > 0);
  finally
    M.Free;
  end;
  AssertEquals('Açu', Value('select nome from pc_cidade where id = 1'));
end;

procedure TServerTest.SavesAnOrderWithItsItems;
var
  Failed: Boolean;
  Items, Orders: TCDMemTable;
  QItems: TCDQuery;
  Source: TDataSource;

  procedure Add(ATable: TCDMemTable; const AName: String);
  begin
    ATable.Append;
    ATable.FieldByName('nome').AsString := AName;
    ATable.Post;
  end;

  function Of_(const ACity: String): String;
  begin
    Result := Value('select count(*) from pc_item i join pc_cidade c on c.id = i.cidade where c.nome = '''
      + ACity + '''');
  end;

begin
  C.Execute('create table pc_item (id ' + KeyType + ' primary key, cidade integer not null, '
    + 'nome varchar(20) not null unique, qtd integer, foreign key (cidade) references pc_cidade (id))');
  C.Execute('insert into pc_item (cidade, nome) values (1, ''praia'')');
  Orders := TCDMemTable.Create(nil);
  Items := TCDMemTable.Create(nil);
  QItems := TCDQuery.Create(nil);
  Source := TDataSource.Create(nil);
  try
    QItems.Connection := C;
    Q.Open('select * from pc_cidade order by id');
    QItems.Open('select * from pc_item order by id');
    Orders.CopyFrom(Q);
    Orders.UpdateQuery := Q;
    Items.CopyFrom(QItems);
    Items.UpdateQuery := QItems;
    Items.MasterFields := 'id';
    Items.DetailFields := 'cidade';
    Source.DataSet := Orders;
    Items.MasterSource := Source;
    Items.FieldByName('qtd').DefaultExpression := '5';
    // Outra pessoa usou o próximo número
    C.Execute('insert into pc_cidade (nome) values (''Outra'')');
    Add(Orders, 'Olinda');
    Add(Items, 'ladeira');
    Add(Items, 'frevo');
    Add(Orders, 'Caruaru');
    Add(Items, 'feira');
    Add(Items, 'praia');
    Failed := False;
    try
      Orders.ApplyUpdates;
    except
      on E: ECDDatabaseError do
        Failed := True;
    end;
    AssertTrue('nome repetido', Failed);
    AssertFalse(C.InTransaction);
    AssertEquals('nada ficou', '4', Value('select count(*) from pc_cidade'));
    AssertEquals('1', Value('select count(*) from pc_item'));
    AssertEquals('praia', Items.FieldByName('nome').AsString);
    Items.Delete;
    Orders.ApplyUpdates;
    AssertFalse(C.InTransaction);
    AssertEquals('2', Of_('Olinda'));
    AssertEquals('1', Of_('Caruaru'));
    AssertEquals('0', Of_('Outra'));
    AssertEquals('15', Value('select sum(qtd) from pc_item'));
    AssertEquals('Caruaru', Orders.FieldByName('nome').AsString);
    AssertEquals('feira', Items.FieldByName('nome').AsString);
    AssertEquals(Value('select id from pc_cidade where nome = ''Caruaru'''), Items.FieldByName('cidade').AsString);
    AssertTrue(Orders.Locate('nome', 'Olinda', []));
    Orders.Delete;
    Orders.ApplyUpdates;
    AssertEquals('2', Value('select count(*) from pc_item'));
    AssertEquals(0, Orders.ChangeCount + Items.ChangeCount);
  finally
    Items.Free;
    Orders.Free;
    Source.Free;
    QItems.Free;
  end;
end;

procedure TServerTest.SavesTheChangesOfAMemoryTable;
var
  I: Integer;
  T: TCDMemTable;
begin
  C.Execute('create table pc_misto (id integer not null primary key, ' + MixedColumns + ')');
  C.Execute('insert into pc_misto (id, g, n, d, v) values (:i, :g, :n, :d, :v)',
    [1, 9007199254740993, 12.5, EncodeDate(2026, 12, 31), 'água']);
  C.Execute('insert into pc_misto (id, v) values (2, ''b'')');
  C.Execute('insert into pc_misto (id, v) values (3, ''c'')');
  T := TCDMemTable.Create(nil);
  try
    Q.Open('select * from pc_misto order by id');
    T.CopyFrom(Q);
    T.Edit;
    T.FieldByName('v').AsString := 'fogo';
    T.Post;
    T.Next;
    // Todos os tipos de vazio para um valor
    T.Edit;
    T.FieldByName('g').AsLargeInt := 9007199254740995;
    T.FieldByName('f').AsFloat := 0.1;
    T.FieldByName('n').AsFloat := 99.25;
    T.FieldByName('d').AsDateTime := EncodeDate(2027, 1, 2);
    T.FieldByName('dt').AsDateTime := EncodeDate(2027, 1, 2) + EncodeTime(8, 30, 0, 0);
    T.FieldByName('t').AsString := 'texto';
    T.Post;
    T.Next;
    T.Delete;
    T.Append;
    T.FieldByName('id').AsInteger := 4;
    T.FieldByName('v').AsString := 'novo';
    T.Post;
    T.ApplyUpdates(Q);
    AssertFalse(C.InTransaction);
    Q.Refresh;
    AssertEquals(3, Q.RecordCount);
    AssertEquals('fogo', Q.FieldByName('v').AsString);
    AssertEquals('o resto não mudou', 9007199254740993, Q.FieldByName('g').AsLargeInt);
    Q.Next;
    AssertEquals(9007199254740995, Q.FieldByName('g').AsLargeInt);
    AssertEquals(99.25, Q.FieldByName('n').AsFloat);
    AssertEquals('texto', Q.FieldByName('t').AsString);
    AssertEquals(EncodeDate(2027, 1, 2) + EncodeTime(8, 30, 0, 0), Q.FieldByName('dt').AsDateTime, 1 / 86400);
    // Mudar de novo não vê um conflito em nenhum tipo
    T.First;
    for I := 1 to 3 do
    begin
      T.Edit;
      T.FieldByName('v').AsString := 'v' + IntToStr(I);
      T.Post;
      T.Next;
    end;
    T.ApplyUpdates(Q);
    // Tudo ou nada, com o erro no fim
    T.First;
    T.Delete;
    T.Append;
    T.FieldByName('id').AsInteger := 2;
    T.Post;
    try
      T.ApplyUpdates(Q);
      Fail('Gravou uma chave repetida');
    except
      on E: ECDDatabaseError do
        AssertEquals(E.Message, Ord(ekUniqueKey), Ord(E.Kind));
    end;
    Q.Refresh;
    AssertEquals(3, Q.RecordCount);
    AssertEquals('v1', Q.FieldByName('v').AsString);
    T.CancelUpdates;
    AssertEquals(3, T.RecordCount);
    // E outra pessoa muda o registro
    T.Locate('id', 4, []);
    T.Edit;
    T.FieldByName('v').AsString := 'meu';
    T.Post;
    C.Execute('update pc_misto set v = ''deles'' where id = 4');
    try
      T.ApplyUpdates(Q);
      Fail('Não viu o conflito');
    except
      on E: ECDConflictError do
        AssertFalse(E.RecordDeleted);
    end;
    // O número que o banco dá volta para a tabela
    C.Execute('create table pc_numero (id ' + KeyType + ' primary key, nome varchar(20))');
    Q.Open('select * from pc_numero');
    T.CopyFrom(Q);
    for I := 1 to 3 do
    begin
      T.Append;
      T.FieldByName('nome').AsString := 'n' + IntToStr(I);
      T.Post;
    end;
    T.ApplyUpdates(Q);
    Q.Refresh;
    AssertEquals(3, Q.RecordCount);
    T.First;
    while not T.EOF do
    begin
      AssertTrue(Q.Locate('id', T.FieldByName('id').Value, []));
      AssertEquals(T.FieldByName('nome').AsString, Q.FieldByName('nome').AsString);
      T.Next;
    end;
  finally
    T.Free;
  end;
end;

// Os campos criados pela janela Campos, com os tipos que o banco disse
procedure TServerTest.FieldsOfTheForm;
var
  Defs: TFieldDefs;
  F: TField;
  I: Integer;
begin
  C.Execute('create table pc_misto (id integer not null primary key, ' + MixedColumns + ')');
  Q.Open('select * from pc_misto');
  Defs := TFieldDefs.Create(nil);
  try
    Defs.Assign(Q.FieldDefs);
    Q.Close;
    for I := 0 to Defs.Count - 1 do
    begin
      F := DefaultFieldClasses[Defs[I].DataType].Create(Q);
      F.FieldName := Defs[I].Name;
      if Defs[I].Size > 0 then
        F.Size := Defs[I].Size;
      F.DataSet := Q;
    end;
  finally
    Defs.Free;
  end;
  Q.Open;
  Q.Append;
  Q.FieldByName('id').AsInteger := 1;
  Q.FieldByName('g').AsLargeInt := 9007199254740993;
  Q.FieldByName('n').AsFloat := 12.5;
  Q.FieldByName('d').AsDateTime := EncodeDate(2026, 12, 31);
  Q.FieldByName('v').AsString := 'água';
  Q.Post;
  Q.Close;
  Q.Open;
  AssertEquals(9007199254740993, Q.FieldByName('g').AsLargeInt);
  AssertEquals(12.5, Q.FieldByName('n').AsFloat);
  AssertEquals(EncodeDate(2026, 12, 31), Trunc(Q.FieldByName('d').AsDateTime));
  AssertEquals('água', Q.FieldByName('v').AsString);
  // A chave primária também vale com os campos do formulário
  Q.Edit;
  Q.FieldByName('v').AsString := 'fogo';
  Q.Post;
  Q.Close;
  Q.Open;
  AssertEquals('fogo', Q.FieldByName('v').AsString);
  Q.Delete;
  AssertTrue(Q.IsEmpty);
end;

procedure TServerTest.OpenCities;
begin
  Q.CachedUpdates := True;
  Q.SQL.Text := 'select * from pc_cidade order by id';
  Q.Open;
end;

procedure TServerTest.OpensAndPings;
begin
  AssertTrue(C.Ping);
  AssertEquals('Natal', Value('select nome from pc_cidade where id = 1'));
  C.Close;
  AssertFalse(C.Ping);
  C.Open;
  AssertTrue(C.Ping);
end;

procedure TServerTest.WrongPassword;
begin
  // O root do MariaDB no Windows aceita um administrador do Windows com qualquer senha
  Other.UserName := 'pc_ninguem';
  Other.Password := 'errada';
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
    begin
      AssertEquals(E.Message, Ord(ekConnection), Ord(E.Kind));
      AssertEquals('a senha apareceu', 0, Pos('errada', E.Message));
      AssertEquals('a senha foi informada', 0, Pos('Falta a senha', E.Message));
    end;
  end;
  AssertFalse(Other.Connected);
  // Sem nenhuma, o erro diz o que fazer
  Other.Password := '';
  try
    Other.Open;
    Fail('devia falhar sem senha');
  except
    on E: ECDDatabaseError do
      AssertEquals(E.Message + ' ' + E.SQLState, 1, Pos('Falta a senha', E.Message));
  end;
end;

procedure TServerTest.PasswordWithQuotes;
const
  Password = 'a''b\c d"e';
var
  Text: String;
begin
  Text := StringReplace(Password, '''', '''''', []);
  if Kind = dkMySQL then
  begin
    Text := StringReplace(Text, '\', '\\', []);
    C.Execute('create or replace user pc_teste@''%'' identified by ''' + Text + '''');
    C.Execute('grant all on ' + C.DatabaseName + '.* to pc_teste@''%''');
  end
  else if Kind = dkFirebird then
    C.Execute('create or alter user pc_teste password ''' + Text + '''')
  else
  begin
    try
      C.Execute('create user pc_teste');
    except
      on ECDDatabaseError do ;
    end;
    C.Execute('alter user pc_teste password ''' + Text + '''');
  end;
  Other.UserName := 'pc_teste';
  Other.Password := Password;
  Other.Open;
  AssertTrue(Other.Ping);
end;

procedure TServerTest.WrongPort;
begin
  Other.Port := 1;
  Other.Server.ConnectTimeout := 2;
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
      AssertEquals(E.Message, Ord(ekConnection), Ord(E.Kind));
  end;
end;

procedure TServerTest.EachErrorHasItsKind;
begin
  Fails(ekUniqueKey, 'insert into pc_cidade (nome) values (''Natal'')');
  Fails(ekRequired, 'insert into pc_cidade (nome) values (null)');
  Fails(ekForeignKey, 'insert into pc_pessoa values (1, 30, 99)');
  C.Execute('insert into pc_pessoa values (1, 30, 1)');
  Fails(ekForeignKey, 'delete from pc_cidade where id = 1');
  Fails(ekUniqueKey, 'insert into pc_pessoa values (1, 30, 1)');
  Fails(ekCheck, 'insert into pc_pessoa values (2, -1, 1)');
  Fails(ekSQL, 'insert into pc_nada values (1)');
  Fails(ekSQL, 'select campo from pc_cidade');
  Fails(ekSQL, 'isto nao e sql');
end;

procedure TServerTest.AnErrorDoesNotSpoilTheConnection;
begin
  Fails(ekSQL, 'insert into pc_nada values (1)');
  AssertEquals(1, C.Execute('update pc_cidade set nome = ''Manaus'' where id = 2'));
  C.StartTransaction;
  C.StartTransaction;
  Fails(ekSQL, 'insert into pc_nada values (1)');
  C.Rollback;
  AssertEquals(1, C.Execute('update pc_cidade set nome = ''Santos'' where id = 3'));
  C.Commit;
  AssertEquals('Santos', Value('select nome from pc_cidade where id = 3'));
end;

procedure TServerTest.CommandsAreSavedAtOnce;
begin
  AssertEquals(3, C.Execute('update pc_cidade set nome = concat(nome, ''!'')'
    .Replace('concat(nome, ''!'')', BoolToStr(Kind = dkMySQL, 'concat(nome, ''!'')', 'nome || ''!'''))));
  Other.Open;
  AssertEquals(1, Other.Execute('delete from pc_cidade where nome = ''Belem!'''));
  AssertEquals('2', Value('select count(*) from pc_cidade'));
end;

procedure TServerTest.NestedTransactions;
begin
  C.StartTransaction;
  C.Execute('update pc_cidade set nome = ''um'' where id = 1');
  C.StartTransaction;
  C.Execute('update pc_cidade set nome = ''dois'' where id = 2');
  C.Rollback;
  C.StartTransaction;
  C.Execute('update pc_cidade set nome = ''tres'' where id = 3');
  C.Commit;
  C.Commit;
  AssertEquals('um', Value('select nome from pc_cidade where id = 1'));
  AssertEquals('Recife', Value('select nome from pc_cidade where id = 2'));
  AssertEquals('tres', Value('select nome from pc_cidade where id = 3'));
end;

procedure TServerTest.ClosingUndoesTheTransaction;
begin
  C.StartTransaction;
  C.Execute('delete from pc_cidade');
  C.Close;
  AssertEquals('3', Value('select count(*) from pc_cidade'));
end;

procedure TServerTest.EditsAndGetsTheKey;
begin
  Q.SQL.Text := 'select * from pc_cidade order by id';
  Q.Open;
  Q.Append;
  Q.FieldByName('nome').AsString := 'São João';
  Q.Post;
  AssertEquals('a chave veio do banco', 4, Q.FieldByName('id').AsInteger);
  AssertEquals('São João', Value('select nome from pc_cidade where id = 4'));
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Olinda';
  Q.Post;
  AssertEquals('Olinda', Value('select nome from pc_cidade where id = 4'));
  Q.Delete;
  AssertEquals('3', Value('select count(*) from pc_cidade'));
  AssertEquals(0, Q.ChangeCount);
end;

procedure TServerTest.SavesOnlyWhatChanged;
begin
  C.Execute('create table pc_misto (id integer not null primary key, nome varchar(20), '
    + 'valor numeric(10,2), quando timestamp)');
  C.Execute('insert into pc_misto values (1, ''um'', 1.5, ''2026-01-31 10:20:30'')');
  Q.DetectConflicts := False;
  Q.SQL.Text := 'select * from pc_misto';
  Q.Open;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'dois';
  Other.Execute('update pc_misto set valor = 9 where id = 1');
  Q.Post;
  AssertEquals('dois', Value('select nome from pc_misto'));
  AssertEquals('o campo que não mudei fica como o outro gravou', '9',
    Copy(Value('select valor from pc_misto'), 1, 1));
  // Gravar o mesmo valor não é um erro
  Q.Edit;
  Q.FieldByName('nome').AsString := 'dois';
  Q.Post;
  Q.Edit;
  Q.FieldByName('nome').Clear;
  Q.FieldByName('valor').AsFloat := 2.25;
  Q.Post;
  AssertEquals('1', Value('select count(*) from pc_misto where nome is null and valor = 2.25'));
  Q.Edit;
  Q.FieldByName('id').AsInteger := 7;
  Q.Post;
  AssertEquals('a chave também muda', '7', Value('select id from pc_misto'));
  AssertEquals(0, Q.ChangeCount);
end;

procedure TServerTest.AllOrNothing;
begin
  OpenCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Mossoro';
  Q.Post;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Manaus';
  Q.Post;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Belem';
  Q.Post;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
      AssertEquals(E.Message, Ord(ekUniqueKey), Ord(E.Kind));
  end;
  AssertEquals(3, Q.ChangeCount);
  AssertEquals('Natal', Value('select nome from pc_cidade where id = 1'));
  AssertEquals('3', Value('select count(*) from pc_cidade'));
  AssertTrue(Q.Locate('nome', 'Manaus', []));
  AssertTrue('a chave desfeita não pode ficar', Q.FieldByName('id').IsNull);
  Q.Last;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Santos';
  Q.Post;
  Q.ApplyUpdates;
  AssertEquals(0, Q.ChangeCount);
  AssertEquals('5', Value('select count(*) from pc_cidade'));
  AssertEquals('Mossoro', Value('select nome from pc_cidade where id = 1'));
end;

procedure TServerTest.ConflictsAreFound;
begin
  OpenCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  Other.Execute('update pc_cidade set nome = ''Deles'' where id = 1');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
    begin
      AssertEquals(1, Length(E.Fields));
      AssertEquals('Natal', E.Fields[0].Original);
      AssertEquals('Meu', E.Fields[0].Mine);
      AssertEquals('Deles', E.Fields[0].Theirs);
    end;
  end;
  AssertEquals('Deles', Value('select nome from pc_cidade where id = 1'));
end;

procedure TServerTest.DeletedByOther;
begin
  OpenCities;
  Q.Delete;
  Other.Execute('delete from pc_cidade where id = 1');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
      AssertTrue(E.RecordDeleted);
  end;
end;

procedure TServerTest.TypesComeBackTheSame;
begin
  C.Execute('create table pc_misto (id integer not null primary key, ' + MixedColumns + ')');
  Q.SQL.Text := 'insert into pc_misto values (:id, :g, :f, :n, :d, :dt, :h, :t, :x, :v)';
  Q.ParamByName('id').AsInteger := 1;
  Q.ParamByName('g').AsLargeInt := 9007199254740993;
  Q.ParamByName('f').AsFloat := 0.1;
  Q.ParamByName('n').AsCurrency := 1234.56;
  Q.ParamByName('d').AsDate := EncodeDate(2026, 12, 30);
  Q.ParamByName('dt').AsDateTime := EncodeDate(1999, 2, 28) + EncodeTime(23, 59, 58, 0);
  Q.ParamByName('h').AsTime := EncodeTime(7, 8, 9, 0);
  Q.ParamByName('t').AsString := 'coração' + LineEnding + 'd''água \ %s';
  Q.ParamByName('x').AsBlob := TBytes.Create(0, 1, 39, 92, 255);
  Q.ParamByName('v').AsString := 'ação';
  Q.ExecSQL;
  Q.SQL.Text := 'select * from pc_misto';
  Q.Open;
  AssertTrue('inteiro grande', Q.FieldByName('g').AsLargeInt = 9007199254740993);
  AssertEquals(0.1, Q.FieldByName('f').AsFloat);
  AssertTrue('decimal', Q.FieldByName('n').AsCurrency = 1234.56);
  AssertEquals('2026-12-30', FormatDateTime('yyyy-mm-dd', Q.FieldByName('d').AsDateTime));
  AssertEquals('1999-02-28 23:59:58', FormatDateTime('yyyy-mm-dd hh:nn:ss', Q.FieldByName('dt').AsDateTime));
  AssertEquals('07:08:09', FormatDateTime('hh:nn:ss', Q.FieldByName('h').AsDateTime));
  AssertEquals('coração' + LineEnding + 'd''água \ %s', Q.FieldByName('t').AsString);
  AssertEquals(5, Length(Q.FieldByName('x').AsBytes));
  AssertEquals(39, Q.FieldByName('x').AsBytes[2]);
  AssertEquals(255, Q.FieldByName('x').AsBytes[4]);
  AssertEquals('ação', Q.FieldByName('v').AsString);
end;

procedure TServerTest.SameValueIsNotAConflict;
var
  I: Integer;
begin
  TypesComeBackTheSame;
  C.Execute('insert into pc_misto (id) values (2)');
  Q.Close;
  Q.Open;
  for I := 1 to 3 do
  begin
    Q.First;
    while not Q.EOF do
    begin
      Q.Edit;
      Q.FieldByName('v').AsString := 'volta ' + IntToStr(I);
      Q.Post;
      Q.Next;
    end;
  end;
  AssertEquals('volta 3', Value('select min(v) from pc_misto'));
  AssertEquals('2', Value('select count(*) from pc_misto'));
end;

procedure TServerTest.BusyRecord;
begin
  OpenCities;
  Other.StartTransaction;
  Other.Execute('update pc_cidade set nome = ''Deles'' where id = 1');
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
      AssertEquals(IntToStr(E.NativeCode) + ' ' + E.Message, Ord(ekBusy), Ord(E.Kind));
  end;
  AssertEquals(1, Q.ChangeCount);
  Other.Rollback;
  Q.ApplyUpdates;
  AssertEquals('Meu', Value('select nome from pc_cidade where id = 1'));
end;

procedure TServerTest.Lost(Sender: TObject);
begin
  Inc(FLost);
end;

procedure TServerTest.LostConnection;
begin
  C.OnConnectionLost := @Lost;
  C.StartTransaction;
  C.Execute('update pc_cidade set nome = ''perdido'' where id = 1');
  Other.Open;
  Kill;
  Fails(ekConnection, 'update pc_cidade set nome = ''x'' where id = 2');
  AssertTrue(FLost > 0);
  AssertFalse(C.Ping);
  C.Close;
  AssertFalse(C.InTransaction);
  C.Open;
  AssertTrue(C.Ping);
  AssertEquals('Natal', Value('select nome from pc_cidade where id = 1'));
end;

procedure TServerTest.QueryStaysOpen;
var
  I: Integer;
begin
  Q.SQL.Text := 'select * from pc_cidade where id > :id order by id';
  for I := 0 to 2 do
  begin
    C.StartTransaction;
    Q.ParamByName('id').AsInteger := I;
    Q.Open;
    if Odd(I) then
      C.Commit
    else
      C.Rollback;
    AssertTrue(Q.Active);
    AssertEquals(3 - I, Q.RecordCount);
    Q.Last;
    AssertEquals('Belem', Q.FieldByName('nome').AsString);
    Q.Close;
  end;
end;

procedure TServerTest.MasterAndDetail;
var
  Detail: TCDQuery;
  Source: TDataSource;
begin
  C.Execute('insert into pc_pessoa values (1, 30, 1)');
  C.Execute('insert into pc_pessoa values (2, 31, 2)');
  C.Execute('insert into pc_pessoa values (3, 32, 2)');
  Source := TDataSource.Create(nil);
  Detail := TCDQuery.Create(nil);
  try
    Q.SQL.Text := 'select * from pc_cidade order by id';
    Q.Open;
    Source.DataSet := Q;
    Detail.Connection := C;
    Detail.MasterSource := Source;
    Detail.SQL.Text := 'select * from pc_pessoa where cidade = :id order by id';
    Detail.Open;
    AssertEquals(1, Detail.RecordCount);
    Q.Next;
    AssertEquals(2, Detail.RecordCount);
    Detail.Edit;
    Detail.FieldByName('idade').AsInteger := 40;
    Detail.Post;
    Q.Prior;
    AssertEquals(30, Detail.FieldByName('idade').AsInteger);
    Q.Next;
    AssertEquals(40, Detail.FieldByName('idade').AsInteger);
  finally
    Detail.Free;
    Source.Free;
  end;
end;

procedure TServerTest.ManyRecords;
var
  I: Integer;
  Start: QWord;
begin
  OpenCities;
  for I := 1 to 1000 do
  begin
    Q.Append;
    Q.FieldByName('nome').AsString := 'cidade ' + IntToStr(I);
    Q.Post;
  end;
  Start := GetTickCount64;
  Q.ApplyUpdates;
  Write(ErrOutput, Variable, ' 1000: incluir ', GetTickCount64 - Start, ' ms');
  Q.First;
  while not Q.EOF do
  begin
    Q.Edit;
    Q.FieldByName('nome').AsString := Q.FieldByName('nome').AsString + '.';
    Q.Post;
    Q.Next;
  end;
  Start := GetTickCount64;
  Q.ApplyUpdates;
  Write(ErrOutput, ', mudar ', GetTickCount64 - Start, ' ms');
  Q.Close;
  Start := GetTickCount64;
  Q.Open;
  WriteLn(ErrOutput, ', ler ', GetTickCount64 - Start, ' ms');
  AssertEquals(1003, Q.RecordCount);
  AssertEquals('0', Value('select count(*) from pc_cidade where nome not like ''%.'''));
end;

{ TPostgreSQLTest }

class function TPostgreSQLTest.Variable: String;
begin
  Result := 'PASCRAFT_PG';
end;

class function TPostgreSQLTest.Kind: TCDDatabaseKind;
begin
  Result := dkPostgreSQL;
end;

class function TPostgreSQLTest.KeyType: String;
begin
  Result := 'serial';
end;

class function TPostgreSQLTest.Script: String;
begin
  Result := '\restrict abc'#10'SELECT pg_catalog.set_config(''search_path'', ''public'', false);'#10
    + 'create table pc_script (id serial primary key, nome varchar(20));'#10
    + 'create or replace function pc_f() returns trigger language plpgsql as $$ begin new.nome := ''a;b''; return new; end $$;'#10
    + 'create trigger pc_t before insert on pc_script for each row execute procedure pc_f();'#10
    + 'insert into pc_script (nome) values (''x'');'#10'insert into pc_script (nome) values (E''it\''s;'');'#10
    + '\unrestrict abc'#10;
end;

class function TPostgreSQLTest.MixedColumns: String;
begin
  Result := 'g bigint, f double precision, n numeric(10,2), d date, dt timestamp, h time, t text, x bytea, v varchar(20)';
end;

{ A chave "generated always" e a coluna calculada não aceitam nem o valor que já têm }
procedure TPostgreSQLTest.ColumnsTheDatabaseFills;
begin
  C.Execute('create table pc_misto (id integer generated always as identity primary key, '
    + 'nome varchar(20), obs text, maiusculo text generated always as (upper(nome)) stored)');
  C.Execute('insert into pc_misto (nome, obs) values (''um'', ''antes'')');
  Q.SQL.Text := 'select * from pc_misto order by id';
  Q.Open;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'dois';
  Q.Post;
  AssertEquals('DOIS', Value('select maiusculo from pc_misto'));
  AssertEquals('a linha mostra o que o banco preencheu', 'DOIS', Q.FieldByName('maiusculo').AsString);
  Q.Edit;
  Q.FieldByName('obs').AsString := 'depois';
  Q.Post;
  AssertEquals('depois', Value('select obs from pc_misto'));
  Q.Append;
  Q.FieldByName('nome').AsString := 'novo';
  Q.Post;
  AssertEquals('a chave veio do banco', 2, Q.FieldByName('id').AsInteger);
  AssertEquals('NOVO', Q.FieldByName('maiusculo').AsString);
  // Um erro no meio não deixa nada do que o banco preencheu antes dele
  Q.CachedUpdates := True;
  Q.First;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'volta';
  Q.Post;
  Q.Next;
  Q.Edit;
  Q.FieldByName('nome').AsString := StringOfChar('x', 20);
  Q.Post;
  Other.Execute('alter table pc_misto add check (length(nome) < 15)');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do;
  end;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'cabe';
  Q.Post;
  Q.ApplyUpdates;
  AssertEquals('CABE', Q.FieldByName('maiusculo').AsString);
  Q.First;
  AssertEquals('VOLTA', Q.FieldByName('maiusculo').AsString);
  Q.Last;
  Q.CachedUpdates := False;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'mudado';
  Q.Post;
  AssertEquals('MUDADO', Value('select maiusculo from pc_misto where id = 2'));
  Q.Delete;
  AssertEquals('1', Value('select count(*) from pc_misto'));
end;

procedure TPostgreSQLTest.Kill;
begin
  Other.Execute('do $$ begin perform pg_terminate_backend(' + Value('select pg_backend_pid()') + ') @ end $$'
    .Replace('@', ';'));
end;

procedure TPostgreSQLTest.OpenQueriesShareOneConnection;
var
  I: Integer;
  Queries: array[1..5] of TCDQuery;
begin
  Other.Open;
  for I := 1 to 5 do
  begin
    Queries[I] := TCDQuery.Create(nil);
    Queries[I].Connection := C;
    Queries[I].SQL.Text := 'select * from pc_cidade';
    Queries[I].Open;
  end;
  try
    // A de C e a de Other
    AssertEquals('2', Value('select count(*) from pg_stat_activity where datname = current_database()'));
  finally
    for I := 1 to 5 do
      Queries[I].Free;
  end;
end;

{ TFirebirdTest }

class function TFirebirdTest.Variable: String;
begin
  Result := 'PASCRAFT_FB';
end;

class function TFirebirdTest.Kind: TCDDatabaseKind;
begin
  Result := dkFirebird;
end;

class function TFirebirdTest.KeyType: String;
begin
  Result := 'integer generated by default as identity';
end;

class function TFirebirdTest.Script: String;
begin
  Result := 'SET SQL DIALECT 3;'#10'create table pc_script (id integer not null primary key, nome varchar(20));'#10
    + 'SET TERM ^ ;'#10'create trigger pc_t for pc_script active before insert position 0 as begin new.nome = ''a;b''; end^'#10
    + 'SET TERM ; ^'#10'insert into pc_script values (1, ''x'');'#10'COMMIT WORK;'#10
    + 'execute block as declare i integer; begin i = 2; insert into pc_script values (:i, ''y''); end;'#10;
end;

class function TFirebirdTest.MixedColumns: String;
begin
  Result := 'g bigint, f double precision, n numeric(10,2), d date, dt timestamp, h time, '
    + 't blob sub_type text, x blob sub_type binary, v varchar(20)';
end;

procedure TFirebirdTest.Kill;
begin
  Other.Execute('delete from mon$attachments where mon$attachment_id = '
    + Value('select current_connection from rdb$database'));
end;

{ TMySQLTest }

class function TMySQLTest.Variable: String;
begin
  Result := 'PASCRAFT_MY';
end;

class function TMySQLTest.Kind: TCDDatabaseKind;
begin
  Result := dkMySQL;
end;

class function TMySQLTest.KeyType: String;
begin
  Result := 'integer auto_increment';
end;

class function TMySQLTest.Script: String;
begin
  Result := '/*!40101 SET NAMES utf8mb4 */;'#10'# it''s; um comentário'#10
    + 'create table pc_script (id integer auto_increment primary key, nome varchar(20)) engine=InnoDB;'#10
    + 'DELIMITER //'#10'create trigger pc_t before insert on pc_script for each row begin set new.nome = ''a;b''; end//'#10
    + 'DELIMITER ;'#10'insert into pc_script (nome) values (''it\''s;'');'#10'select * from pc_script;'#10
    + 'insert into pc_script (nome) values (''y'');'#10;
end;

class function TMySQLTest.MixedColumns: String;
begin
  Result := 'g bigint, f double, n numeric(10,2), d date, dt datetime, h time, t text, x blob, v varchar(20)';
end;

procedure TMySQLTest.Kill;
begin
  Other.Execute('kill ' + Value('select connection_id()'));
end;

procedure Add(ATest: TTestCaseClass; const AVariable: String);
begin
  if GetEnvironmentVariable(AVariable) <> '' then
    RegisterTest(ATest)
  else
    WriteLn(ErrOutput, AVariable, ' não existe: este banco não foi testado');
end;

var
  Runner: TTestRunner;
begin
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  Add(TPostgreSQLTest, 'PASCRAFT_PG');
  Add(TFirebirdTest, 'PASCRAFT_FB');
  Add(TMySQLTest, 'PASCRAFT_MY');
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
