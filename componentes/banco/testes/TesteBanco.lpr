program TesteBanco;

{$mode objfpc}{$H+}

{ Os testes dos componentes de banco. Sai com código 1 se algum falhar. }

uses
  Classes, SysUtils, DB, fpcunit, testregistry, testutils, consoletestrunner,
  PasCraftDBDriver, PasCraftDBSQLite, PasCraftDB;

type

  { TSQLiteTest }

  TSQLiteTest = class(TTestCase)
  private
    FFile, FLog: String;
    C, Other: TPcConnection;
    Q: TPcQuery;
    procedure Fails(AKind: TPcErrorKind; const ASQL: String; const AText: String = '');
    procedure Log(Sender: TObject; const ASQL: String);
    function Value(const ASQL: String): String;
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure OpensCreatesAndCloses;
    procedure MissingFileIsNotCreated;
    procedure AFileThatIsNotADatabase;
    procedure WrongOptions;
    procedure MissingLibrary;
    procedure AccentsInTheFileNameAndInTheData;
    procedure ParametersAndTypes;
    procedure CommandsAreSavedAtOnce;
    procedure CommitAndRollback;
    procedure NestedTransactions;
    procedure ClosingUndoesTheTransaction;
    procedure AFailedCommitCanBeFixed;
    procedure EachErrorHasItsKind;
    procedure PercentInAnErrorMessage;
    procedure SecondCommandIsRefused;
    procedure AnOpenQueryDoesNotBlockOthers;
    procedure BusyDatabase;
    procedure ReadOnlyDatabase;
    procedure QueryStaysOpenAfterCommit;
    procedure FreeingInAnyOrder;
    procedure LogsTheSQL;
    procedure PasswordStaysOutOfTheForm;
    procedure DesignerDoesNotConnect;
  end;

procedure TSQLiteTest.SetUp;
begin
  // O número do processo deixa rodar vários ao mesmo tempo
  FFile := GetTempDir(False) + 'pascraft-banco-' + IntToStr(GetProcessID) + '.db';
  DeleteFile(FFile);
  FLog := '';
  C := TPcConnection.Create(nil);
  C.DatabaseName := FFile;
  C.SQLite.CreateIfMissing := True;
  Other := TPcConnection.Create(nil);
  Other.DatabaseName := FFile;
  Other.SQLite.BusyTimeout := 50;
  Q := TPcQuery.Create(nil);
  Q.Connection := C;
  C.Execute('create table cidade (id integer primary key, nome varchar(60) not null unique)');
  C.Execute('create table pessoa (id integer primary key, nome varchar(60), idade integer check (idade >= 0), '
    + 'cidade integer references cidade (id) deferrable initially immediate)');
  C.Execute('insert into cidade values (1, ''Natal'')');
end;

procedure TSQLiteTest.TearDown;
begin
  FreeAndNil(Q);
  FreeAndNil(C);
  FreeAndNil(Other);
  if FileExists(FFile) then
    AssertTrue('o arquivo ficou preso', DeleteFile(FFile));
end;

procedure TSQLiteTest.Log(Sender: TObject; const ASQL: String);
begin
  FLog := FLog + ASQL + '|';
end;

function TSQLiteTest.Value(const ASQL: String): String;
var
  V: TPcQuery;
begin
  V := TPcQuery.Create(nil);
  try
    V.Connection := C;
    V.SQL.Text := ASQL;
    V.Open;
    Result := V.Fields[0].AsString;
  finally
    V.Free;
  end;
end;

procedure TSQLiteTest.Fails(AKind: TPcErrorKind; const ASQL: String; const AText: String);
begin
  try
    C.Execute(ASQL);
  except
    on E: EPcDatabaseError do
    begin
      AssertEquals(ASQL + ' -> ' + E.Message, Ord(AKind), Ord(E.Kind));
      AssertEquals(Trim(ASQL), Trim(E.SQL));
      if AText <> '' then
        AssertTrue(E.Message, Pos(AText, E.Message) > 0);
      Exit;
    end;
  end;
  Fail('devia falhar: ' + ASQL);
end;

procedure TSQLiteTest.OpensCreatesAndCloses;
begin
  AssertTrue(C.Connected);
  AssertTrue(C.Ping);
  C.Close;
  AssertFalse(C.Connected);
  AssertFalse(C.Ping);
  C.SQLite.CreateIfMissing := False;
  C.Connected := True;
  AssertEquals('Natal', Value('select nome from cidade'));
end;

procedure TSQLiteTest.MissingFileIsNotCreated;
begin
  Other.DatabaseName := FFile + '.nao';
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
    begin
      AssertEquals(Ord(ekConnection), Ord(E.Kind));
      AssertTrue(E.Message, Pos('CreateIfMissing', E.Message) > 0);
    end;
  end;
  AssertFalse(FileExists(FFile + '.nao'));
end;

procedure TSQLiteTest.AFileThatIsNotADatabase;
var
  L: TStringList;
begin
  L := TStringList.Create;
  try
    L.Text := StringOfChar('x', 4000);
    L.SaveToFile(FFile + '.txt');
  finally
    L.Free;
  end;
  Other.DatabaseName := FFile + '.txt';
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(E.Message, Ord(ekConnection), Ord(E.Kind));
  end;
  AssertFalse(Other.Connected);
  AssertTrue(DeleteFile(FFile + '.txt'));
end;

procedure TSQLiteTest.WrongOptions;
begin
  try
    C.DatabaseName := 'outro';
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(Ord(ekOption), Ord(E.Kind));
  end;
  Other.DatabaseName := '';
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(Ord(ekOption), Ord(E.Kind));
  end;
  Q.Connection := nil;
  Q.SQL.Text := 'select 1';
  try
    Q.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(Ord(ekOption), Ord(E.Kind));
  end;
end;

procedure TSQLiteTest.MissingLibrary;
begin
  // A DLL só é solta quando a última conexão fecha
  C.Close;
  C.SQLite.LibraryFile := 'c:\nao\existe.dll';
  try
    C.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
    begin
      AssertEquals(E.Message, Ord(ekLibrary), Ord(E.Kind));
      AssertTrue(E.Message, Pos('existe.dll', E.Message) > 0);
    end;
  end;
  C.SQLite.LibraryFile := '';
  C.Open;
  AssertTrue(C.Connected);
end;

procedure TSQLiteTest.AccentsInTheFileNameAndInTheData;
var
  Name: UnicodeString;
begin
  Name := UnicodeString(FFile) + UnicodeString(#$00E7#$00E3#$00E9) + '.db';
  Other.DatabaseName := UTF8Encode(Name);
  Other.SQLite.CreateIfMissing := True;
  Other.Open;
  AssertTrue('nome do arquivo', FileExists(Name));
  Other.Close;
  AssertTrue(DeleteFile(Name));

  Q.SQL.Text := 'insert into cidade values (2, :nome)';
  Q.ParamByName('nome').AsString := 'São João';
  Q.ExecSQL;
  AssertEquals('São João', Value('select nome from cidade where id = 2'));
  AssertEquals('8', Value('select length(nome) from cidade where id = 2'));
end;

procedure TSQLiteTest.ParametersAndTypes;
begin
  C.Execute('create table tipo (i bigint, f double, d datetime, b boolean, t text, x blob, n numeric(10,2))');
  Q.SQL.Text := 'insert into tipo values (:i, :f, :d, :b, :t, :x, :n)';
  Q.ParamByName('i').AsLargeInt := 9007199254740993;
  Q.ParamByName('f').AsFloat := 1.25;
  Q.ParamByName('d').AsDateTime := EncodeDate(2026, 12, 30) + EncodeTime(18, 5, 7, 0);
  Q.ParamByName('b').AsBoolean := True;
  Q.ParamByName('t').AsString := 'd''agua';
  Q.ParamByName('x').AsBlob := TBytes.Create(0, 1, 255);
  Q.ParamByName('n').Clear;
  Q.ExecSQL;
  Q.SQL.Text := 'select * from tipo where i = :i';
  Q.ParamByName('i').AsLargeInt := 9007199254740993;
  Q.Open;
  AssertEquals(1, Q.RecordCount);
  AssertTrue(Q.FieldByName('i').AsLargeInt = 9007199254740993);
  AssertEquals(1.25, Q.FieldByName('f').AsFloat);
  AssertEquals('2026-12-30 18:05:07', FormatDateTime('yyyy-mm-dd hh:nn:ss', Q.FieldByName('d').AsDateTime));
  AssertTrue(Q.FieldByName('b').AsBoolean);
  AssertEquals('d''agua', Q.FieldByName('t').AsString);
  AssertEquals(3, Length(Q.FieldByName('x').AsBytes));
  AssertTrue(Q.FieldByName('n').IsNull);
end;

procedure TSQLiteTest.CommandsAreSavedAtOnce;
begin
  AssertEquals(1, C.Execute('insert into cidade values (2, ''Recife'')'));
  AssertFalse(C.InTransaction);
  Other.Open;
  AssertEquals(2, Other.Execute('update cidade set nome = nome || ''!'''));
  AssertEquals('Recife!', Value('select nome from cidade where id = 2'));
end;

procedure TSQLiteTest.CommitAndRollback;
begin
  C.StartTransaction;
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.Rollback;
  AssertEquals('1', Value('select count(*) from cidade'));
  C.StartTransaction;
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.Commit;
  AssertEquals('2', Value('select count(*) from cidade'));
  AssertEquals(0, C.TransactionLevel);
  try
    C.Commit;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(Ord(ekTransaction), Ord(E.Kind));
  end;
end;

procedure TSQLiteTest.NestedTransactions;
begin
  C.StartTransaction;
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.StartTransaction;
  C.Execute('insert into cidade values (3, ''Belem'')');
  AssertEquals(2, C.TransactionLevel);
  C.Rollback;
  C.StartTransaction;
  C.Execute('insert into cidade values (4, ''Manaus'')');
  C.Commit;
  AssertTrue(C.InTransaction);
  C.Commit;
  AssertEquals('1,2,4', Value('select group_concat(id) from cidade'));
end;

procedure TSQLiteTest.ClosingUndoesTheTransaction;
begin
  C.StartTransaction;
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.Close;
  AssertFalse(C.InTransaction);
  AssertEquals('1', Value('select count(*) from cidade'));
end;

procedure TSQLiteTest.AFailedCommitCanBeFixed;
begin
  C.StartTransaction;
  C.Execute('pragma defer_foreign_keys = on');
  C.Execute('insert into pessoa values (1, ''Ana'', 30, 9)');
  try
    C.Commit;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(E.Message, Ord(ekForeignKey), Ord(E.Kind));
  end;
  AssertTrue(C.InTransaction);
  C.Execute('update pessoa set cidade = 1');
  C.Commit;
  AssertEquals('1', Value('select count(*) from pessoa'));
end;

procedure TSQLiteTest.EachErrorHasItsKind;
begin
  Fails(ekUniqueKey, 'insert into cidade values (1, ''Outra'')');
  Fails(ekUniqueKey, 'insert into cidade values (2, ''Natal'')', 'cidade.nome');
  Fails(ekRequired, 'insert into cidade values (2, null)');
  Fails(ekForeignKey, 'insert into pessoa values (1, ''Ana'', 30, 9)');
  Fails(ekCheck, 'insert into pessoa values (1, ''Ana'', -1, 1)');
  Fails(ekSQL, 'insert into nada values (1)', 'nada');
  Fails(ekSQL, 'isto nao e sql');
  Q.SQL.Text := 'select campo from cidade';
  try
    Q.Open;
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(Ord(ekSQL), Ord(E.Kind));
  end;
  // Depois do erro a conexão continua servindo
  AssertEquals(1, C.Execute('insert into cidade values (2, ''Recife'')'));
end;

procedure TSQLiteTest.PercentInAnErrorMessage;
begin
  Fails(ekSQL, 'select "100%s" from "tabela %d"', '%d');
end;

procedure TSQLiteTest.SecondCommandIsRefused;
begin
  Fails(ekSQL, 'insert into cidade values (2, ''a''); delete from cidade');
  AssertEquals('1', Value('select count(*) from cidade'));
  AssertEquals(1, C.Execute('insert into cidade values (2, ''a;b--c''); -- fim;' + LineEnding + '/* ; x */ ;'));
  C.Execute('create trigger g after insert on cidade begin update cidade set nome = ''x'' where id = 1; '
    + 'delete from pessoa; end');
  AssertFalse(PcHasSecondCommand('select ''it''''s; ok'', "a;b", [c;d]'));
  AssertTrue(PcHasSecondCommand('select 1;select 2'));
end;

procedure TSQLiteTest.AnOpenQueryDoesNotBlockOthers;
begin
  Q.SQL.Text := 'select * from cidade';
  Q.Open;
  AssertEquals(1, Other.Execute('insert into cidade values (2, ''Recife'')'));
  AssertEquals(1, Q.RecordCount);
end;

procedure TSQLiteTest.BusyDatabase;
begin
  C.StartTransaction;
  C.Execute('insert into cidade values (2, ''Recife'')');
  try
    Other.Execute('insert into cidade values (3, ''Belem'')');
    Fail('devia falhar');
  except
    on E: EPcDatabaseError do
      AssertEquals(E.Message, Ord(ekBusy), Ord(E.Kind));
  end;
  C.Commit;
  AssertEquals(1, Other.Execute('insert into cidade values (3, ''Belem'')'));
end;

procedure TSQLiteTest.ReadOnlyDatabase;
begin
  C.Close;
  C.SQLite.CreateIfMissing := False;
  C.SQLite.ReadOnly := True;
  AssertEquals('Natal', Value('select nome from cidade'));
  Fails(ekReadOnly, 'delete from cidade');
end;

procedure TSQLiteTest.QueryStaysOpenAfterCommit;
begin
  C.StartTransaction;
  Q.SQL.Text := 'select * from cidade';
  Q.Open;
  C.Commit;
  AssertTrue(Q.Active);
  AssertEquals('Natal', Q.FieldByName('nome').AsString);
  C.StartTransaction;
  C.Rollback;
  AssertTrue(Q.Active);
end;

procedure TSQLiteTest.FreeingInAnyOrder;
begin
  Q.SQL.Text := 'select * from cidade';
  Q.Open;
  FreeAndNil(C);
  AssertTrue(Q.Connection = nil);
  AssertFalse(Q.Active);
end;

procedure TSQLiteTest.LogsTheSQL;
begin
  C.OnLog := @Log;
  C.Execute('delete from pessoa');
  AssertTrue(FLog, Pos('delete from pessoa', FLog) > 0);
  C.OnLog := nil;
  FLog := '';
  C.Execute('delete from pessoa');
  AssertEquals('', FLog);
end;

procedure TSQLiteTest.PasswordStaysOutOfTheForm;

  function Form: String;
  var
    M: TMemoryStream;
    T: TStringStream;
  begin
    M := TMemoryStream.Create;
    T := TStringStream.Create('');
    try
      M.WriteComponent(Other);
      M.Position := 0;
      ObjectBinaryToText(M, T);
      Result := T.DataString;
    finally
      T.Free;
      M.Free;
    end;
  end;

begin
  Other.Password := 'segredo';
  AssertEquals(0, Pos('segredo', Form));
  AssertTrue(Form, Pos('SQLite.BusyTimeout = 50', Form) > 0);
  Other.SavePassword := True;
  AssertTrue(Pos('segredo', Form) > 0);
end;

type
  TDesignedConnection = class(TPcConnection)
  end;

  TDesignedQuery = class(TPcQuery)
  end;

procedure TSQLiteTest.DesignerDoesNotConnect;
var
  D: TDesignedConnection;
  E: TDesignedQuery;
begin
  D := TDesignedConnection.Create(nil);
  E := TDesignedQuery.Create(nil);
  try
    D.SetDesigning(True);
    E.SetDesigning(True);
    D.DatabaseName := FFile;
    D.Connected := True;
    D.Loaded;
    AssertTrue('fica anotado', D.Connected);
    AssertFalse('mas não abre', D.Ping);
    E.Connection := D;
    E.SQL.Text := 'select * from cidade';
    E.Active := True;
    AssertFalse(E.Active);
    AssertFalse(D.Ping);
  finally
    E.Free;
    D.Free;
  end;
end;

var
  Runner: TTestRunner;
begin
  // Como em um programa da LCL: textos em UTF-8
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  RegisterTest(TSQLiteTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
