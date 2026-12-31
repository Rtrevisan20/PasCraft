program TesteScript;

{$mode objfpc}{$H+}

{
  Testes do TCDScript no SQLite, e da separação dos comandos nos quatro bancos.
  Os que precisam de um servidor ficam em TesteServidores.
}

uses
  Classes, SysUtils, DB, fpcunit, testregistry, consoletestrunner, CraftDAC.Driver, CraftDAC.DB,
  CraftDAC.Script;

type

  { TScriptTest }

  TScriptTest = class(TTestCase)
  private
    C: TCDConnection;
    S: TCDScript;
    FContinue: Boolean;
    FFile, FSeen: String;
    function Count(const ATable: String): Integer;
    procedure Failed(Sender: TObject; const ACommand: TCDCommand; AError: ECDDatabaseError;
      var AContinue: Boolean);
    procedure Fails(const AText: String; ALine: Integer; const AMessage: String);
    procedure Progress(Sender: TObject; const ACommand: TCDCommand; AIndex, ACount: Integer);
    procedure Save(const ABytes: RawByteString);
    // Os comandos separados por "|"
    procedure Splits(const AText, AExpected: String; ABackslash: Boolean = False);
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure SplitsCommands;
    procedure KeepsBodiesWhole;
    procedure FollowsTheTerminator;
    procedure KnowsWhereEachStarts;
    procedure RunsAll;
    procedure AllOrNothing;
    procedure CanContinueAfterAnError;
    procedure WithoutATransaction;
    procedure ObeysTheScriptsTransaction;
    procedure RunsInsideMyTransaction;
    procedure RefusesWhatOnlyPsqlReads;
    procedure RunsADump;
    procedure RunsOutsideATransaction;
    procedure ReadsEachEncoding;
    procedure NeedsConnectionAndText;
    procedure ForgetsAFreedConnection;
    procedure ManyCommands;
  end;

procedure TScriptTest.SetUp;
begin
  FFile := GetTempDir(False) + 'pascraft-script-' + IntToStr(GetProcessID) + '.sql';
  FSeen := '';
  FContinue := True;
  C := TCDConnection.Create(nil);
  C.DatabaseName := ':memory:';
  S := TCDScript.Create(nil);
  S.Connection := C;
end;

procedure TScriptTest.TearDown;
begin
  FreeAndNil(S);
  FreeAndNil(C);
  DeleteFile(FFile);
end;

function TScriptTest.Count(const ATable: String): Integer;
var
  Q: TCDQuery;
begin
  Q := TCDQuery.Create(nil);
  try
    Q.Connection := C;
    Q.SQL.Text := 'select count(*) from ' + ATable;
    Q.Open;
    Result := Q.Fields[0].AsInteger;
  finally
    Q.Free;
  end;
end;

procedure TScriptTest.Failed(Sender: TObject; const ACommand: TCDCommand; AError: ECDDatabaseError;
  var AContinue: Boolean);
begin
  FSeen := FSeen + IntToStr(ACommand.Line) + ' ';
  AContinue := FContinue;
end;

procedure TScriptTest.Progress(Sender: TObject; const ACommand: TCDCommand; AIndex, ACount: Integer);
begin
  FSeen := FSeen + IntToStr(AIndex) + '/' + IntToStr(ACount) + ' ';
end;

procedure TScriptTest.Fails(const AText: String; ALine: Integer; const AMessage: String);
begin
  S.SQL.Text := AText;
  try
    S.Execute;
  except
    on E: ECDDatabaseError do
    begin
      AssertTrue(E.Message, Pos(AMessage, E.Message) > 0);
      AssertEquals(E.Message, ALine, S.ErrorLine);
      Exit;
    end;
  end;
  Fail('Não falhou: ' + AText);
end;

procedure TScriptTest.Splits(const AText, AExpected: String; ABackslash: Boolean);
var
  Command: TCDCommand;
  All: String;
begin
  All := '';
  for Command in CDSplitScript(AText, ABackslash) do
  begin
    if All <> '' then
      All := All + '|';
    All := All + Command.SQL;
  end;
  AssertEquals(AExpected, All);
end;

procedure TScriptTest.SplitsCommands;
begin
  Splits('select 1; select 2 ;', 'select 1|select 2');
  Splits('select 1', 'select 1');
  Splits(' ; ;; -- nada'#10' /* nada; */ ;', '');
  Splits('select ''a;b'', "c;d", [e;f], `g;h`; x', 'select ''a;b'', "c;d", [e;f], `g;h`|x');
  Splits('select ''it''''s; ok''; b', 'select ''it''''s; ok''|b');
  Splits('a -- b; c'#10'd; e', 'a -- b; c'#10'd|e');
  Splits('a /* b; c */ d; e', 'a /* b; c */ d|e');
  // MySQL
  Splits('a ''x\'';y''; b', 'a ''x\'';y''|b', True);
  Splits('# it''s; '#10'a; /*!40101 SET x=1 */; b', 'a|/*!40101 SET x=1 */|b', True);
  // PostgreSQL
  Splits('do $$ begin a; b; end $$; c', 'do $$ begin a; b; end $$|c');
  Splits('do $x$ a; $$ ; b $x$; c', 'do $x$ a; $$ ; b $x$|c');
  Splits('select E''it\''s; x''; b', 'select E''it\''s; x''|b');
  Splits('select $1; select $2', 'select $1|select $2');
  // Um texto que não fecha não pode travar
  Splits('a; b ''c; d', 'a|b ''c; d');
  Splits('a; b $$ c; d', 'a|b $$ c; d');
end;

procedure TScriptTest.KeepsBodiesWhole;
const
  SQLiteBody = 'create trigger t after insert on x begin update x set a = case when a > 1 then 2 else 3 end; delete from y; end';
  MySQLBody = 'create procedure p() begin declare v int; if v = 1 then set v = 2; end if; while v < 5 do set v = v + 1; end while; '
    + 'case v when 1 then set v = 2; end case; begin select 1; end; end';
  FirebirdBody = 'create or alter procedure p (a int) returns (b int) as declare variable x int; declare y int; begin x = 1; suspend; end';
begin
  Splits(SQLiteBody + '; drop table z', SQLiteBody + '|drop table z');
  Splits(MySQLBody + '; drop table z', MySQLBody + '|drop table z', True);
  Splits(FirebirdBody + '; drop table z', FirebirdBody + '|drop table z');
  Splits('execute block as declare i int; begin i = 1; end; a', 'execute block as declare i int; begin i = 1; end|a');
  // Sem corpo, acaba no primeiro ";"
  Splits('create trigger t before insert on x for each row set new.a = 1; b', 'create trigger t before insert on x for each row set new.a = 1|b', True);
  Splits('create trigger t before insert on x execute function f(); b', 'create trigger t before insert on x execute function f()|b');
  Splits('create function f() returns int as $$ begin a; end $$ language plpgsql; b', 'create function f() returns int as $$ begin a; end $$ language plpgsql|b');
  Splits('begin; a; end; b', 'begin|a|end|b');
  Splits('create table trigger_x (a int); b', 'create table trigger_x (a int)|b');
end;

procedure TScriptTest.FollowsTheTerminator;
begin
  Splits('a; delimiter //'#10'create procedure p() begin b; c; end//'#13#10'DELIMITER ;'#10'd; e',
    'a|create procedure p() begin b; c; end|d|e', True);
  Splits('delimiter $$'#10'a; b$$'#10'delimiter ;'#10'c', 'a; b|c', True);
  Splits('set term ^ ;'#10'create trigger t for x as begin a; end^'#10'SET TERM ; ^'#10'b; c',
    'create trigger t for x as begin a; end|b|c');
end;

procedure TScriptTest.KnowsWhereEachStarts;
var
  List: TCDCommands;
begin
  List := CDSplitScript('-- título'#13#10'a;'#13#10#13#10'b'#13#10'c; d');
  AssertEquals(3, Length(List));
  AssertEquals(2, List[0].Line);
  AssertEquals(4, List[1].Line);
  AssertEquals(5, List[2].Line);
end;

procedure TScriptTest.RunsAll;
begin
  S.OnProgress := @Progress;
  S.SQL.Text := 'create table x (a int, b varchar(20));'#10'insert into x values (1, '':nome; ação'');'#10
    + 'create table y (a int);'#10'create trigger t after insert on x begin insert into y values (new.a); insert into y values (9); end;'#10
    + 'insert into x values (2, null);'#10'select * from x;';
  AssertEquals(6, S.Execute);
  AssertEquals('1/6 2/6 3/6 4/6 5/6 6/6 ', FSeen);
  AssertEquals(2, Count('x'));
  AssertEquals(2, Count('y'));
  AssertEquals(1, Count('x where b = '':nome; ação'''));
  AssertFalse(C.InTransaction);
  AssertEquals(0, S.ErrorLine);
end;

procedure TScriptTest.AllOrNothing;
begin
  C.Execute('create table x (a int primary key)');
  Fails('insert into x values (1);'#10'create table z (a int);'#10#10'insert into x values (1);'#10'insert into x values (2)', 4, 'Linha 4: Já existe');
  AssertEquals(0, Count('x'));
  AssertEquals(0, Count('sqlite_master where name = ''z'''));
  AssertFalse(C.InTransaction);
end;

procedure TScriptTest.CanContinueAfterAnError;
begin
  S.OnError := @Failed;
  S.SQL.Text := 'create table x (a int primary key);'#10'insert into x values (1);'#10'insert into x values (1);'#10'nada disso;'#10'insert into x values (2)';
  AssertEquals(3, S.Execute);
  AssertEquals('3 4 ', FSeen);
  AssertEquals(2, Count('x'));
  // O evento também pode só anotar
  FContinue := False;
  Fails('insert into x values (3); insert into x values (1)', 1, 'Já existe');
  AssertEquals(2, Count('x'));
end;

procedure TScriptTest.WithoutATransaction;
begin
  S.UseTransaction := False;
  Fails('create table x (a int primary key); insert into x values (1);'#10'insert into x values (1)', 2, 'Já existe');
  AssertEquals(1, Count('x'));
  Fails('begin; insert into x values (2)', 0, 'não confirmou');
  AssertEquals(1, Count('x'));
  AssertFalse(C.InTransaction);
end;

procedure TScriptTest.ObeysTheScriptsTransaction;
begin
  Fails('create table x (a int primary key); begin transaction; insert into x values (1); commit;'#10'insert into x values (2); insert into x values (2)', 2, 'Já existe');
  AssertEquals(1, Count('x'));
  S.SQL.Text := 'insert into x values (5); rollback; insert into x values (6); savepoint p; insert into x values (7); rollback to p; end;';
  S.Execute;
  AssertEquals(1, Count('x where a = 6'));
  AssertEquals(2, Count('x'));
end;

procedure TScriptTest.RunsInsideMyTransaction;
begin
  C.Execute('create table x (a int primary key)');
  C.StartTransaction;
  C.Execute('insert into x values (1)');
  // Só o que o script fez é desfeito
  Fails('insert into x values (2); insert into x values (2)', 1, 'Já existe');
  AssertEquals(1, C.TransactionLevel);
  AssertEquals(1, Count('x'));
  Fails('insert into x values (3);'#10'commit', 2, 'já há uma aberta');
  AssertEquals(1, Count('x'));
  S.SQL.Text := 'insert into x values (4)';
  S.Execute;
  AssertEquals(1, C.TransactionLevel);
  C.Rollback;
  AssertEquals(0, Count('x'));
end;

procedure TScriptTest.RefusesWhatOnlyPsqlReads;
begin
  Fails('create table x (a int);'#10'\connect outro'#10'select 1', 2, 'é do psql');
  AssertEquals(0, Count('sqlite_master'));
end;

procedure TScriptTest.RunsADump;
begin
  // Como o .dump do sqlite3: a tabela filha vem antes, com as chaves estrangeiras desligadas
  S.SQL.Text := 'PRAGMA foreign_keys=OFF;'#10'BEGIN TRANSACTION;'#10'CREATE TABLE f (a int references p(a));'#10
    + 'INSERT INTO f VALUES(1);'#10'CREATE TABLE p (a integer primary key);'#10'INSERT INTO p VALUES(1);'#10'COMMIT;';
  AssertEquals(7, S.Execute);
  AssertEquals(1, Count('f'));
  // E voltam a valer depois
  Fails('insert into f values (99)', 1, 'depende');
end;

procedure TScriptTest.RunsOutsideATransaction;
begin
  S.SQL.Text := 'vacuum; attach '':memory:'' as outro; create table outro.x (a int)';
  AssertEquals(3, S.Execute);
  C.Execute('vacuum');
  C.StartTransaction;
  try
    C.Execute('vacuum');
    Fail('vacuum em uma transação');
  except
    on ECDDatabaseError do;
  end;
  C.Rollback;
end;

procedure TScriptTest.Save(const ABytes: RawByteString);
var
  F: TFileStream;
begin
  F := TFileStream.Create(FFile, fmCreate);
  try
    F.WriteBuffer(ABytes[1], Length(ABytes));
  finally
    F.Free;
  end;
end;

procedure TScriptTest.ReadsEachEncoding;
const
  Text = 'select ''ação''';
begin
  Save(Text);
  S.LoadFromFile(FFile);
  AssertEquals('UTF-8', Text, Trim(S.SQL.Text));
  Save(#$EF#$BB#$BF + Text);
  S.LoadFromFile(FFile);
  AssertEquals('BOM', Text, Trim(S.SQL.Text));
  Save('select ''a'#$E7#$E3'o''');
  S.LoadFromFile(FFile);
  AssertEquals('ANSI', Text, Trim(S.SQL.Text));
  Save(#$FF#$FE's'#0'e'#0'l'#0'e'#0'c'#0't'#0' '#0''''#0'a'#0#$E7#0#$E3#0'o'#0''''#0);
  S.LoadFromFile(FFile);
  AssertEquals('UTF-16', Text, Trim(S.SQL.Text));
end;

procedure TScriptTest.NeedsConnectionAndText;
begin
  Fails('-- só um comentário', 0, 'vazio');
  S.Connection := nil;
  Fails('select 1', 0, 'Connection');
end;

procedure TScriptTest.ForgetsAFreedConnection;
begin
  FreeAndNil(C);
  AssertTrue(S.Connection = nil);
end;

procedure TScriptTest.ManyCommands;
var
  I: Integer;
  Start: QWord;
begin
  S.SQL.Add('create table x (a int, b varchar(40));');
  for I := 1 to 10000 do
    S.SQL.Add('insert into x values (' + IntToStr(I) + ', ''um texto; qualquer'');');
  Start := GetTickCount64;
  AssertEquals(10001, S.Execute);
  WriteLn('10 mil comandos: ', GetTickCount64 - Start, ' ms');
  AssertEquals(10000, Count('x'));
end;

var
  Runner: TTestRunner;

begin
  // Como em um programa da LCL: textos em UTF-8
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  RegisterTest(TScriptTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
