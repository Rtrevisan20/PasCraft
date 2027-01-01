program TesteMonitor;

{$mode objfpc}{$H+}
{$codepage utf8}

// Testes do TCDMonitor em um banco SQLite na memória.

uses
  Classes, SysUtils, Variants, DB, fpcunit, testregistry, consoletestrunner, CraftDAC.Driver, CraftDAC.DB,
  CraftDAC.Monitor;

type
  TMonitorTest = class(TTestCase)
  private
    C: TCDConnection;
    FLast: TCDMonitorCommand;
    FSeen: Integer;
    M: TCDMonitor;
    Q: TCDQuery;
    procedure AsksAgain(Sender: TObject; const ACommand: TCDMonitorCommand);
    procedure Keep(Sender: TObject; const ACommand: TCDMonitorCommand);
    // O único comando que apareceu, a partir dos registros
    function Only: String;
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure ShowsQueriesAndCommands;
    procedure ShowsTheValues;
    procedure ShowsTransactions;
    procedure ShowsErrors;
    procedure MeasuresTheTime;
    procedure HidesWhatSQLdbAsks;
    procedure WritesAFile;
    procedure StartsAndStops;
    procedure TheEventMayUseTheDatabase;
    procedure ManyCommands;
  end;

procedure TMonitorTest.SetUp;
begin
  FSeen := 0;
  C := TCDConnection.Create(nil);
  C.DatabaseName := ':memory:';
  C.Execute('create table x (a integer primary key, b varchar(40))');
  C.Execute('insert into x values (1, ''um''), (2, ''dois''), (3, ''três'')');
  Q := TCDQuery.Create(nil);
  Q.Connection := C;
  M := TCDMonitor.Create(nil);
  M.Connection := C;
end;

procedure TMonitorTest.TearDown;
begin
  FreeAndNil(M);
  FreeAndNil(Q);
  FreeAndNil(C);
end;

procedure TMonitorTest.Keep(Sender: TObject; const ACommand: TCDMonitorCommand);
begin
  AssertTrue(Sender = M);
  Inc(FSeen);
  FLast := ACommand;
end;

procedure TMonitorTest.AsksAgain(Sender: TObject; const ACommand: TCDMonitorCommand);
begin
  Inc(FSeen);
  C.Execute('update x set b = b');
end;

function TMonitorTest.Only: String;
begin
  AssertEquals(M.Lines.Text, 1, M.Lines.Count);
  Result := M.Lines[0];
  Delete(Result, 1, Pos(' ms  ', Result) + 4);
  M.Clear;
end;

procedure TMonitorTest.ShowsQueriesAndCommands;
begin
  Q.Open('select *'#13#10'  from x');
  AssertEquals('3 registros  select * from x', Only);
  Q.Open('select * from x where a > 9');
  AssertEquals('0 registros  select * from x where a > 9', Only);
  // De novo, sem fechar o comando preparado
  Q.Refresh;
  AssertEquals('0 registros  select * from x where a > 9', Only);
  C.Execute('update x set b = ''z'' where a < 3');
  AssertEquals('2 registros  update x set b = ''z'' where a < 3', Only);
  C.Execute('create table y (a int)');
  AssertEquals('create table y (a int)', Only);
  C.Execute('pragma foreign_keys = on');
  AssertEquals('pragma foreign_keys = on', Only);
end;

procedure TMonitorTest.ShowsTheValues;
begin
  C.Execute('insert into x values (:n, :t)', [9, 'água']);
  AssertEquals('1 registro  insert into x values (:n, :t)  [n=9, t=''água'']', Only);
  C.Execute('insert into x values (:n, :t)', [10, Null]);
  AssertEquals('1 registro  insert into x values (:n, :t)  [n=10, t=vazio]', Only);
  M.ShowValues := False;
  C.Execute('update x set b = :t', ['segredo']);
  AssertEquals('5 registros  update x set b = :t', Only);
  M.ShowValues := True;
  C.Execute('update x set b = :t', [StringOfChar('a', 5000)]);
  AssertTrue(Length(Only) < 300);
  // O que a gravação de uma consulta manda
  Q.Open('select * from x where a = 9');
  M.Clear;
  Q.Edit;
  Q.FieldByName('b').AsString := 'novo';
  Q.Post;
  AssertTrue(M.Lines.Text, Pos('update', LowerCase(M.Lines.Text)) > 0);
  AssertTrue(M.Lines.Text, Pos('''novo''', M.Lines.Text) > 0);
end;

procedure TMonitorTest.ShowsTransactions;
begin
  C.StartTransaction;
  AssertEquals('START TRANSACTION', Only);
  C.Execute('delete from x');
  AssertEquals('3 registros  delete from x', Only);
  C.Rollback;
  AssertEquals('ROLLBACK', Only);
  M.ShowTransactions := False;
  C.StartTransaction;
  C.Commit;
  AssertEquals(0, M.Lines.Count);
end;

procedure TMonitorTest.ShowsErrors;

  procedure Fails(const ASQL, AText: String);
  begin
    try
      C.Execute(ASQL);
      Fail('Aceitou ' + ASQL);
    except
      on E: ECDDatabaseError do ;
    end;
    AssertEquals(M.Lines.Text, 1, M.Lines.Count);
    AssertTrue(M.Lines[0], Pos(AText, M.Lines[0]) > 0);
    M.Clear;
  end;

begin
  // Um erro aparece mesmo que seja rápido
  M.MinTime := 60000;
  Fails('insert into x values (1, ''de novo'')', 'ERRO: ');
  Fails('select nada from x', 'select nada from x  ERRO: ');
  C.Execute('update x set b = b');
  AssertEquals(0, M.Lines.Count);
end;

procedure TMonitorTest.MeasuresTheTime;
begin
  M.OnCommand := @Keep;
  // O SQLite trabalha enquanto entrega os registros
  Q.Open('with recursive n(i) as (select 1 union all select i + 1 from n where i < 300000) '
    + 'select max(i) from n');
  AssertEquals(1, FSeen);
  AssertTrue(FloatToStr(FLast.Elapsed), (FLast.Elapsed > 5) and (FLast.Elapsed < 20000));
  AssertEquals(1, FLast.Rows);
  AssertEquals(Ord(mkCommand), Ord(FLast.Kind));
  AssertEquals(Now, FLast.When, 1 / 24 / 60);
end;

procedure TMonitorTest.HidesWhatSQLdbAsks;
var
  List: TStringList;
begin
  List := TStringList.Create;
  try
    C.GetTableNames(List);
    AssertEquals(M.Lines.Text, 0, M.Lines.Count);
    M.ShowInternal := True;
    C.GetTableNames(List);
    AssertTrue(M.Lines.Count > 0);
  finally
    List.Free;
  end;
end;

procedure TMonitorTest.WritesAFile;
var
  List: TStringList;
  Name: String;
  Refused: Boolean;
begin
  Name := GetTempFileName(GetTempDir, 'mon');
  List := TStringList.Create;
  try
    M.FileName := Name;
    C.Execute('update x set b = ''água''');
    M.Active := False;
    C.Execute('update x set b = ''fora''');
    // Continua de onde parou
    M.Active := True;
    C.Execute('delete from x');
    M.FileName := '';
    List.LoadFromFile(Name);
    AssertEquals(List.Text, 2, List.Count);
    AssertTrue(Pos('''água''', List[0]) > 0);
    AssertTrue(Pos('delete from x', List[1]) > 0);
    Refused := False;
    try
      M.FileName := Name + PathDelim + 'nada' + PathDelim + 'x.txt';
    except
      on E: ECDDatabaseError do
        Refused := Pos('não conseguiu gravar', E.Message) > 0;
    end;
    AssertTrue(Refused);
  finally
    List.Free;
    DeleteFile(Name);
  end;
end;

procedure TMonitorTest.StartsAndStops;
var
  Second: TCDMonitor;
begin
  // Começa com a consulta já preparada
  M.Active := False;
  Q.SQL.Text := 'select * from x';
  Q.Prepare;
  Q.Open;
  AssertEquals(0, M.Lines.Count);
  M.Active := True;
  Q.Close;
  Q.Open;
  AssertEquals('3 registros  select * from x', Only);
  Second := TCDMonitor.Create(nil);
  try
    Second.Connection := C;
    C.Execute('delete from x where a = 1');
    AssertEquals(1, Second.Lines.Count);
    AssertEquals(1, M.Lines.Count);
  finally
    Second.Free;
  end;
  M.MaxLines := 2;
  C.Execute('delete from x where a = 2');
  C.Execute('delete from x where a = 3');
  AssertEquals(2, M.Lines.Count);
  // Trocar de banco cria outro conector, e o monitor continua
  Q.Close;
  C.Close;
  C.Database := dkPostgreSQL;
  C.Database := dkSQLite;
  M.Clear;
  C.Execute('create table z (a int)');
  AssertEquals('create table z (a int)', Only);
  FreeAndNil(Q);
  FreeAndNil(C);
  AssertNull(M.Connection);
end;

procedure TMonitorTest.TheEventMayUseTheDatabase;
begin
  M.OnCommand := @AsksAgain;
  C.Execute('delete from x where a = 1');
  AssertEquals(1, FSeen);
  AssertEquals(1, M.Lines.Count);
end;

procedure TMonitorTest.ManyCommands;
var
  I: Integer;
  Start: QWord;
begin
  C.StartTransaction;
  Start := GetTickCount64;
  for I := 10 to 5009 do
    C.Execute('insert into x values (:a, :b)', [I, 'texto']);
  WriteLn('5 mil comandos com o monitor: ', GetTickCount64 - Start, ' ms');
  C.Commit;
  AssertEquals(1000, M.Lines.Count);
end;

var
  Runner: TTestRunner;

begin
  // Como em um programa da LCL: textos em UTF-8
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  RegisterTest(TMonitorTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
