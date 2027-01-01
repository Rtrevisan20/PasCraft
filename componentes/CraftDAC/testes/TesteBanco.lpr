program TesteBanco;

{$mode objfpc}{$H+}

{ Os testes dos componentes de banco. Sai com código 1 se algum falhar. }

uses
  Classes, SysUtils, DB, fpcunit, testregistry, testutils, consoletestrunner,
  CraftDAC.Driver, CraftDAC.SQLite, CraftDAC.DB;

type

  { TSQLiteTest }

  TSQLiteTest = class(TTestCase)
  private
    FAction: TCDConflictAction;
    FFile, FLog: String;
    C, Other: TCDConnection;
    Q: TCDQuery;
    procedure Fails(AKind: TCDErrorKind; const ASQL: String; const AText: String = '');
    procedure Conflict(Sender: TObject; AConflict: ECDConflictError; var AAction: TCDConflictAction);
    procedure EditCities;
    procedure Log(Sender: TObject; const ASQL: String);
    function Value(const ASQL: String): String;
    procedure CalcDouble(ADataSet: TDataSet);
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
    {$IFDEF UNIX}
    procedure APathFromWindows;
    {$ENDIF}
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
    procedure PostSavesAtOnce;
    procedure ARefusedDeleteComesBack;
    procedure CachedUpdatesWait;
    procedure AllOrNothing;
    procedure GeneratedKeysAreForgottenOnFailure;
    procedure UpdatesInsideATransaction;
    procedure ConflictsAreFound;
    procedure ConflictInAMemo;
    procedure DeletedByOther;
    procedure ConflictActions;
    procedure WithoutTheKeyNothingIsSaved;
    procedure SameValueIsNotAConflict;
    procedure MasterAndDetail;
    procedure ValuesInTheCall;
    procedure ValuesOfEachType;
    procedure SaysHowManyValues;
    procedure FieldsOfTheForm;
    procedure FieldsThatDoNotMatch;
    procedure RefreshEndsItsReading;
  end;

procedure TSQLiteTest.SetUp;
begin
  // O número do processo deixa rodar vários ao mesmo tempo
  FFile := GetTempDir(False) + 'pascraft-banco-' + IntToStr(GetProcessID) + '.db';
  DeleteFile(FFile);
  FLog := '';
  C := TCDConnection.Create(nil);
  C.DatabaseName := FFile;
  C.SQLite.CreateIfMissing := True;
  Other := TCDConnection.Create(nil);
  Other.DatabaseName := FFile;
  Other.SQLite.BusyTimeout := 50;
  Q := TCDQuery.Create(nil);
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

procedure TSQLiteTest.Fails(AKind: TCDErrorKind; const ASQL: String; const AText: String);
begin
  try
    C.Execute(ASQL);
  except
    on E: ECDDatabaseError do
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

procedure TSQLiteTest.Conflict(Sender: TObject; AConflict: ECDConflictError;
  var AAction: TCDConflictAction);
begin
  FLog := FLog + AConflict.Message + '|';
  AAction := FAction;
end;

procedure TSQLiteTest.EditCities;
begin
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.Execute('insert into cidade values (3, ''Belem'')');
  Q.CachedUpdates := True;
  Q.SQL.Text := 'select * from cidade order by id';
  Q.Open;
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
    on E: ECDDatabaseError do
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
    on E: ECDDatabaseError do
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
    on E: ECDDatabaseError do
      AssertEquals(Ord(ekOption), Ord(E.Kind));
  end;
  Other.DatabaseName := '';
  try
    Other.Open;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
      AssertEquals(Ord(ekOption), Ord(E.Kind));
  end;
  Q.Connection := nil;
  Q.SQL.Text := 'select 1';
  try
    Q.Open;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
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
    on E: ECDDatabaseError do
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

{$IFDEF UNIX}
procedure TSQLiteTest.APathFromWindows;
var
  Folder: String;
begin
  Folder := ExtractFilePath(ExpandFileName(ParamStr(0))) + 'pasta de teste/';
  ForceDirectories(Folder);
  Other.SQLite.CreateIfMissing := True;
  Other.DatabaseName := ExtractFilePath(ExpandFileName(ParamStr(0))) + 'pasta de teste\a.db';
  Other.Open;
  AssertTrue('a barra invertida', FileExists(Folder + 'a.db'));
  Other.Close;
  // Só no WSL, com o teste em um disco do Windows
  if Copy(Folder, 1, 7) = '/mnt/d/' then
  begin
    Other.DatabaseName := 'D:\' + StringReplace(Copy(Folder, 8, MaxInt), '/', '\', [rfReplaceAll]) + 'b.db';
    Other.Open;
    AssertTrue('o disco D:', FileExists(Folder + 'b.db'));
    Other.Close;
    DeleteFile(Folder + 'b.db');
  end;
  DeleteFile(Folder + 'a.db');
  RemoveDir(Folder);
end;
{$ENDIF}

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
    on E: ECDDatabaseError do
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
    on E: ECDDatabaseError do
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
    on E: ECDDatabaseError do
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
  AssertFalse(CDHasSecondCommand('select ''it''''s; ok'', "a;b", [c;d]'));
  AssertTrue(CDHasSecondCommand('select 1;select 2'));
  AssertFalse(CDHasSecondCommand('do $$ begin a; b; end $$;'));
  AssertFalse(CDHasSecondCommand('do $x$ a; $$ ; b; $x$'));
  AssertTrue(CDHasSecondCommand('do $$ a; $$; select 1'));
  AssertTrue(CDHasSecondCommand('select $1; select $2'));
  AssertFalse(CDHasSecondCommand('create or replace procedure p() begin a; b; end'));
  AssertFalse(CDHasSecondCommand('execute block as begin a; b; end'));
  AssertTrue(CDHasSecondCommand('create table trigger_x (a int); drop table y'));
  AssertFalse(CDHasSecondCommand('select ''a\''b;c''', True));
  AssertTrue(CDHasSecondCommand('select ''a\''; drop table x', False));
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
    on E: ECDDatabaseError do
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
  TDesignedConnection = class(TCDConnection)
  end;

  TDesignedQuery = class(TCDQuery)
  end;

procedure TSQLiteTest.DesignerDoesNotConnect;
var
  D: TDesignedConnection;
  E: TDesignedQuery;
  M: TMemoryStream;
begin
  D := TDesignedConnection.Create(nil);
  M := TMemoryStream.Create;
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
    E.SQL.Text := 'select 7 as sete';
    E.Active := True;
    AssertTrue('a consulta também fica anotada', E.Active);
    AssertEquals('mas não abre', 0, E.FieldCount);
    AssertFalse(D.Ping);
    // O programa lê o formulário salvo e abre a consulta
    E.Connection := nil;
    AssertTrue('trocar a conexão não muda a escolha', E.Active);
    M.WriteComponent(E);
    M.Position := 0;
    Q.SQL.Clear;
    M.ReadComponent(Q);
    AssertTrue('abre no programa', Q.Active);
    AssertEquals(7, Q.Fields[0].AsInteger);
    E.Active := False;
    AssertFalse(E.Active);
  finally
    M.Free;
    E.Free;
    D.Free;
  end;
end;

procedure TSQLiteTest.PostSavesAtOnce;
begin
  Q.SQL.Text := 'select * from cidade';
  Q.Open;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Recife';
  Q.Post;
  AssertEquals(0, Q.ChangeCount);
  AssertEquals('a chave veio do banco', 2, Q.FieldByName('id').AsInteger);
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Olinda';
  Q.Post;
  AssertEquals('Olinda', Value('select nome from cidade where id = 2'));
  Q.Delete;
  AssertEquals('1', Value('select count(*) from cidade'));
  AssertFalse(C.InTransaction);
end;

procedure TSQLiteTest.ARefusedDeleteComesBack;
begin
  C.Execute('insert into pessoa values (1, ''Ana'', 30, 1)');
  Q.SQL.Text := 'select * from cidade';
  Q.Open;
  try
    Q.Delete;
    Fail('devia falhar');
  except
    on E: ECDDatabaseError do
      AssertEquals(E.Message, Ord(ekForeignKey), Ord(E.Kind));
  end;
  AssertEquals(1, Q.RecordCount);
  AssertEquals('Natal', Q.FieldByName('nome').AsString);
  AssertEquals(0, Q.ChangeCount);
end;

procedure TSQLiteTest.CachedUpdatesWait;
begin
  EditCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Mossoro';
  Q.Post;
  Q.Next;
  Q.Delete;
  AssertEquals('Natal', Value('select nome from cidade where id = 1'));
  AssertEquals(2, Q.ChangeCount);
  Q.ApplyUpdates;
  AssertEquals(0, Q.ChangeCount);
  AssertEquals('1,3', Value('select group_concat(id) from cidade'));
  AssertEquals('Mossoro', Value('select nome from cidade where id = 1'));
end;

procedure TSQLiteTest.AllOrNothing;
begin
  EditCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Mossoro';
  Q.Post;
  Q.Next;
  Q.Delete;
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
  AssertFalse(C.InTransaction);
  AssertEquals('Natal,Recife,Belem', Value('select group_concat(nome) from (select nome from cidade order by id)'));
  AssertEquals('todas continuam pendentes', 3, Q.ChangeCount);
  // Corrige só o que estava errado e grava de novo
  Q.Last;
  AssertEquals('Belem', Q.FieldByName('nome').AsString);
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Manaus';
  Q.Post;
  Q.ApplyUpdates;
  AssertEquals('Mossoro,Belem,Manaus', Value('select group_concat(nome) from (select nome from cidade order by id)'));
  // E desfazer, depois de uma falha, volta ao que veio do banco
  Q.First;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Belem';
  Q.Post;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on ECDDatabaseError do ;
  end;
  Q.CancelUpdates;
  Q.First;
  AssertEquals('Mossoro', Q.FieldByName('nome').AsString);
end;

procedure TSQLiteTest.GeneratedKeysAreForgottenOnFailure;
begin
  EditCities;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Manaus';
  Q.Post;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Natal';
  Q.Post;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on ECDDatabaseError do ;
  end;
  AssertTrue(Q.Locate('nome', 'Manaus', []));
  AssertTrue('a chave desfeita não pode ficar', Q.FieldByName('id').IsNull);
  // Outro programa usa o número que tinha sido dado
  Other.Execute('insert into cidade values (4, ''Santos'')');
  Q.Last;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Belo Horizonte';
  Q.Post;
  Q.ApplyUpdates;
  AssertTrue(Q.Locate('nome', 'Manaus', []));
  AssertEquals(5, Q.FieldByName('id').AsInteger);
end;

procedure TSQLiteTest.UpdatesInsideATransaction;
begin
  EditCities;
  C.StartTransaction;
  C.Execute('delete from cidade where id = 3');
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Recife';
  Q.Post;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on ECDDatabaseError do ;
  end;
  // Só a gravação foi desfeita; o que veio antes, na transação de fora, não
  AssertEquals(1, C.TransactionLevel);
  C.Commit;
  AssertEquals('2', Value('select count(*) from cidade'));
end;

procedure TSQLiteTest.ConflictsAreFound;
begin
  EditCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  Other.Execute('update cidade set nome = ''Deles'' where id = 1');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
    begin
      AssertEquals(Ord(ekConflict), Ord(E.Kind));
      AssertFalse(E.RecordDeleted);
      AssertEquals(1, Length(E.Fields));
      AssertEquals('nome', E.Fields[0].FieldName);
      AssertEquals('Natal', E.Fields[0].Original);
      AssertEquals('Meu', E.Fields[0].Mine);
      AssertEquals('Deles', E.Fields[0].Theirs);
    end;
  end;
  AssertEquals('Deles', Value('select nome from cidade where id = 1'));
  AssertEquals(1, Q.ChangeCount);
  Q.DetectConflicts := False;
  Q.ApplyUpdates;
  AssertEquals('Meu', Value('select nome from cidade where id = 1'));
end;

procedure TSQLiteTest.ConflictInAMemo;
begin
  C.Execute('create table nota (id integer primary key, titulo varchar(20), texto text)');
  C.Execute('insert into nota values (1, ''a'', ''um'')');
  Q.CachedUpdates := True;
  Q.SQL.Text := 'select * from nota';
  Q.Open;
  Q.Edit;
  Q.FieldByName('titulo').AsString := 'b';
  Q.FieldByName('texto').AsString := 'dois';
  Q.Post;
  Q.ApplyUpdates;
  AssertEquals('dois', Value('select texto from nota'));
  Q.Edit;
  Q.FieldByName('titulo').AsString := 'c';
  Q.Post;
  Other.Execute('update nota set texto = ''tres''');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
    begin
      AssertEquals('texto', E.Fields[0].FieldName);
      AssertEquals('dois', E.Fields[0].Original);
      AssertEquals('tres', E.Fields[0].Theirs);
    end;
  end;
end;

procedure TSQLiteTest.DeletedByOther;
begin
  EditCities;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  Other.Execute('delete from cidade where id = 1');
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
      AssertTrue(E.RecordDeleted);
  end;
  Q.CancelUpdates;
  // Excluir o que já não existe também avisa, e dá para aceitar
  Q.First;
  Q.Delete;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on E: ECDConflictError do
      AssertTrue(E.RecordDeleted);
  end;
  FAction := caKeepTheirs;
  Q.OnConflict := @Conflict;
  Q.ApplyUpdates;
  AssertEquals(0, Q.ChangeCount);
end;

procedure TSQLiteTest.ConflictActions;
begin
  EditCities;
  Q.OnConflict := @Conflict;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  Other.Execute('update cidade set nome = ''Deles'' where id = 1');
  FAction := caStop;
  try
    Q.ApplyUpdates;
    Fail('devia falhar');
  except
    on ECDConflictError do ;
  end;
  FAction := caKeepTheirs;
  Q.ApplyUpdates;
  AssertEquals('Deles', Q.FieldByName('nome').AsString);
  AssertEquals('Deles', Value('select nome from cidade where id = 1'));
  AssertEquals(0, Q.ChangeCount);
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  Q.Post;
  Other.Execute('update cidade set nome = ''De novo'' where id = 1');
  FAction := caKeepMine;
  Q.ApplyUpdates;
  AssertEquals('Meu', Value('select nome from cidade where id = 1'));
end;

procedure TSQLiteTest.WithoutTheKeyNothingIsSaved;

  procedure Refuses(const ASQL: String);
  begin
    Q.Close;
    Q.SQL.Text := ASQL;
    Q.Open;
    Q.Edit;
    Q.FieldByName('v').AsString := 'x';
    try
      Q.Post;
      Fail('devia falhar');
    except
      on E: ECDDatabaseError do
        AssertEquals(E.Message, Ord(ekOption), Ord(E.Kind));
    end;
    Q.CancelUpdates;
  end;

begin
  C.Execute('create table solta (v varchar(10))');
  C.Execute('insert into solta values (''a'')');
  Refuses('select * from solta');
  C.Execute('create table dupla (a integer, b integer, v varchar(10), primary key (a, b))');
  C.Execute('insert into dupla values (1, 1, ''a''), (1, 2, ''b'')');
  Refuses('select a, v from dupla');
  AssertEquals('a,b', Value('select group_concat(v) from dupla'));
end;

procedure TSQLiteTest.SameValueIsNotAConflict;
var
  I: Integer;
begin
  C.Execute('create table misto (id integer primary key, f double, n numeric(10,2), d date, dt datetime, '
    + 'b boolean, t text, x blob, v varchar(20))');
  C.Execute('insert into misto values (1, 0.1, 10.55, ''2026-12-30'', ''2026-12-30 18:05:07'', 1, ''longo'', x''00ff'', ''a'')');
  C.Execute('insert into misto (id, v) values (2, ''a'')');
  Q.SQL.Text := 'select * from misto';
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
  AssertEquals('volta 3', Value('select min(v) from misto'));
  AssertEquals('0.1|10.55|00FF', Value('select f || ''|'' || n || ''|'' || hex(x) from misto where id = 1'));
end;

procedure TSQLiteTest.MasterAndDetail;
var
  Detail: TCDQuery;
  Source: TDataSource;
begin
  C.Execute('insert into cidade values (2, ''Recife'')');
  C.Execute('insert into pessoa values (1, ''Ana'', 30, 1), (2, ''Bia'', 31, 2), (3, ''Caio'', 32, 2)');
  Source := TDataSource.Create(nil);
  Detail := TCDQuery.Create(nil);
  try
    Q.SQL.Text := 'select * from cidade order by id';
    Q.Open;
    Source.DataSet := Q;
    Detail.Connection := C;
    Detail.MasterSource := Source;
    Detail.SQL.Text := 'select * from pessoa where cidade = :id order by id';
    Detail.Open;
    AssertEquals(1, Detail.RecordCount);
    Q.Next;
    AssertEquals(2, Detail.RecordCount);
    AssertEquals('Bia', Detail.FieldByName('nome').AsString);
    Q.Prior;
    AssertEquals('Ana', Detail.FieldByName('nome').AsString);
  finally
    Detail.Free;
    Source.Free;
  end;
end;

procedure TSQLiteTest.ValuesInTheCall;
begin
  AssertEquals(1, C.Execute('insert into cidade values (:id, :nome)', [2, 'Pau d''Arco; ação']));
  AssertEquals(2, C.Execute('update cidade set nome = nome || :fim', ['!']));
  AssertFalse(C.InTransaction);
  Q.Open('select * from cidade where id = :id or nome = :nome order by id', [1, 'Pau d''Arco; ação!']);
  AssertEquals(2, Q.RecordCount);
  // De novo, com o SQL que já está nela, e o tipo do valor pode mudar
  Q.Open([99, 'Natal!']);
  AssertEquals(1, Q.RecordCount);
  Q.Open(['2', Null]);
  AssertEquals(1, Q.RecordCount);
  // Um nome repetido conta uma vez
  Q.Open('select :a as x, :b as y, :a as z', [7, 8]);
  AssertEquals(7, Q.FieldByName('z').AsInteger);
  Q.Open('select count(*) from cidade');
  AssertEquals(2, Q.Fields[0].AsInteger);
  AssertEquals(1, Q.ExecSQL('delete from cidade where id = :id', [2]));
  AssertEquals(0, Q.ExecSQL([2]));
  AssertEquals(1, Q.ExecSQL('delete from cidade'));
  // Desfeito junto com a transação
  C.StartTransaction;
  C.Execute('insert into cidade values (:id, :nome)', [5, 'Assu']);
  C.Rollback;
  Q.Open('select count(*) from cidade', []);
  AssertEquals(0, Q.Fields[0].AsInteger);
end;

procedure TSQLiteTest.ValuesOfEachType;
var
  Day: TDateTime;
  Big: Int64;
begin
  Day := EncodeDate(2026, 12, 31) + EncodeTime(14, 30, 0, 0);
  Big := 9007199254740993;
  C.Execute('create table tipos (i bigint, f double, d datetime, b boolean, t varchar(20), n integer)');
  C.Execute('insert into tipos values (:i, :f, :d, :b, :t, :n)', [Big, 12.5, Day, True, 'água', Null]);
  Q.Open('select * from tipos where d = :d', [Day]);
  AssertEquals(1, Q.RecordCount);
  AssertEquals(Big, Q.FieldByName('i').AsLargeInt);
  AssertEquals(12.5, Q.FieldByName('f').AsFloat);
  AssertEquals(Day, Q.FieldByName('d').AsDateTime, 1 / 86400 / 10);
  AssertTrue(Q.FieldByName('b').AsBoolean);
  AssertEquals('água', Q.FieldByName('t').AsString);
  AssertTrue(Q.FieldByName('n').IsNull);
end;

procedure TSQLiteTest.SaysHowManyValues;

  procedure Check(const ASQL, AText: String; const AValues: array of Variant);
  begin
    try
      C.Execute(ASQL, AValues);
      Fail('Aceitou: ' + ASQL);
    except
      on E: ECDDatabaseError do
        AssertEquals(AText, E.Message);
    end;
  end;

begin
  Check('delete from cidade where id = :id and nome = :nome',
    'O SQL pede 2 valores, para :id, :nome, e recebeu 1', [1]);
  Check('delete from cidade where id = :id', 'O SQL pede 1 valor, para :id, e recebeu 0', []);
  Check('delete from cidade', 'O SQL não tem parâmetros, como :id, e recebeu 2', [1, 2]);
  Q.Open('select count(*) from cidade');
  AssertEquals(1, Q.Fields[0].AsInteger);
end;

// Um campo como os que a janela Campos cria
function FormField(ADataSet: TDataSet; const AName: String; AType: TFieldType; ASize: Integer = 0): TField;
begin
  Result := DefaultFieldClasses[AType].Create(ADataSet);
  Result.FieldName := AName;
  if ASize > 0 then
    Result.Size := ASize;
  Result.DataSet := ADataSet;
end;

procedure TSQLiteTest.FieldsOfTheForm;
var
  Double: TField;
begin
  C.Execute('create table item (id integer primary key autoincrement, nome varchar(20), preco double, cidade integer)');
  C.Execute('insert into item values (:i, :n, :p, :c)', [1, 'Pão de açúcar', 2.5, 1]);
  Q.SQL.Text := 'select * from item order by id';
  FormField(Q, 'nome', ftString, 20);
  FormField(Q, 'preco', ftCurrency);
  FormField(Q, 'id', ftAutoInc);
  Double := FormField(Q, 'dobro', ftFloat);
  Double.FieldKind := fkCalculated;
  Q.OnCalcFields := @CalcDouble;
  Q.Open;
  AssertEquals('Só os do formulário', 4, Q.Fields.Count);
  AssertEquals('Pão de açúcar', Q.FieldByName('nome').AsString);
  AssertEquals(2.5, Q.FieldByName('preco').AsFloat);
  AssertEquals(5.0, Double.AsFloat);
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Café';
  Q.Post;
  Q.Append;
  Q.FieldByName('nome').AsString := 'Chá';
  Q.FieldByName('preco').AsFloat := 1.25;
  Q.Post;
  AssertEquals(2, Q.FieldByName('id').AsInteger);
  Q.Close;
  Q.Open;
  AssertEquals('Café', Q.FieldByName('nome').AsString);
  Q.Last;
  AssertEquals('Chá', Q.FieldByName('nome').AsString);
  AssertEquals(2.5, Double.AsFloat);
end;

procedure TSQLiteTest.RefreshEndsItsReading;
begin
  Q.Open('select * from cidade');
  Q.Refresh;
  C.StartTransaction;
  C.Execute('update cidade set nome = :n', ['x']);
  C.Commit;
  Q.Refresh;
  AssertEquals('x', Q.FieldByName('nome').AsString);
  C.Execute('drop table cidade');
end;

procedure TSQLiteTest.CalcDouble(ADataSet: TDataSet);
begin
  ADataSet.FieldByName('dobro').AsFloat := ADataSet.FieldByName('preco').AsFloat * 2;
end;

procedure TSQLiteTest.FieldsThatDoNotMatch;

  procedure DoesNotOpen(const AText: String);
  begin
    try
      Q.Open;
      Fail('Abriu sem ' + AText);
    except
      on E: ECDDatabaseError do
        AssertTrue(E.Message, Pos(AText, E.Message) > 0);
    end;
    AssertFalse(Q.Active);
  end;

begin
  Q.Name := 'Consulta';
  Q.SQL.Text := 'select id from cidade';
  FormField(Q, 'id', ftInteger);
  FormField(Q, 'nome', ftString, 5);
  DoesNotOpen('Consulta tem o campo nome, que o SQL não devolve');
  Q.SQL.Text := 'select id, 1.5 as nome from cidade';
  DoesNotOpen('TStringField');
  // Um texto menor que o do banco pode
  Q.SQL.Text := 'select id, nome from cidade';
  Q.Open;
  AssertEquals(1, Q.FieldByName('id').AsInteger);
  AssertEquals('Natal', Q.FieldByName('nome').AsString);
  // Uma chave de duas colunas, com uma só no formulário, não serve para gravar
  Q.Close;
  C.Execute('create table par (id integer, outro integer, nome varchar(9), primary key (id, outro))');
  C.Execute('insert into par values (1, 1, ''a'')');
  Q.SQL.Text := 'select * from par';
  Q.Open;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'b';
  try
    Q.Post;
    Fail('Gravou sem a chave inteira');
  except
    on E: ECDDatabaseError do
      AssertTrue(E.Message, Pos('adicione o dela', E.Message) > 0);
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
