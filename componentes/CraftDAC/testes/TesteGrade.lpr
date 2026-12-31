program TesteGrade;

{$mode objfpc}{$H+}

{ A consulta em uma grade e em um campo de verdade, em um programa com janela. }

uses
  Interfaces, Classes, SysUtils, Forms, Controls, StdCtrls, Grids, DB, DBGrids, DBCtrls, LCLType,
  fpcunit, testregistry, consoletestrunner, CraftDAC.Driver, CraftDAC.DB,
  CraftDAC.MemTable;

type
  TGridAccess = class(TDBGrid);

  { TGridTest }

  TGridTest = class(TTestCase)
  private
    C: TCDConnection;
    Form: TForm;
    Edit: TDBEdit;
    Grid: TGridAccess;
    Q: TCDQuery;
    Source: TDataSource;
    FConflicts: Integer;
    procedure Conflict(Sender: TObject; Error: ECDConflictError; var Action: TCDConflictAction);
    function Value(const ASQL: String): String;
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure ShowsAndWalks;
    procedure EditsInTheGrid;
    procedure InsertsAndDeletes;
    procedure ACachedEditWaits;
    procedure AConflictKeepsTheGridUsable;
    procedure ClosingEmptiesTheGrid;
    procedure AMemTableWorksInTheGrid;
  end;

procedure TGridTest.SetUp;
var
  I: Integer;
begin
  C := TCDConnection.Create(nil);
  C.DatabaseName := ':memory:';
  C.Execute('create table cliente (id integer primary key, nome varchar(40) not null, saldo numeric(10,2))');
  for I := 1 to 50 do
    C.Execute('insert into cliente (nome, saldo) values (''João ' + IntToStr(I) + ''', ' + IntToStr(I) + '.5)');
  Q := TCDQuery.Create(nil);
  Q.Connection := C;
  Q.SQL.Text := 'select * from cliente order by id';
  Form := TForm.CreateNew(nil);
  Form.SetBounds(-3000, 0, 500, 400);
  Source := TDataSource.Create(Form);
  Source.DataSet := Q;
  Grid := TGridAccess(TDBGrid.Create(Form));
  Grid.Parent := Form;
  Grid.SetBounds(0, 40, 480, 300);
  Grid.DataSource := Source;
  Edit := TDBEdit.Create(Form);
  Edit.Parent := Form;
  Edit.DataSource := Source;
  Edit.DataField := 'nome';
  Form.Show;
  Q.Open;
  Application.ProcessMessages;
end;

procedure TGridTest.TearDown;
begin
  Form.Free;
  Q.Free;
  C.Free;
end;

function TGridTest.Value(const ASQL: String): String;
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

procedure TGridTest.Conflict(Sender: TObject; Error: ECDConflictError; var Action: TCDConflictAction);
begin
  Inc(FConflicts);
  Action := caKeepTheirs;
end;

procedure TGridTest.ShowsAndWalks;
begin
  AssertEquals(3, Grid.Columns.Count);
  AssertEquals('João 1', Edit.Text);
  Q.Last;
  Application.ProcessMessages;
  AssertEquals('João 50', Edit.Text);
  AssertEquals('João 50', Grid.Columns[1].Field.AsString);
  Q.MoveBy(-10);
  AssertEquals('João 40', Edit.Text);
end;

procedure TGridTest.EditsInTheGrid;
begin
  Grid.SetFocus;
  Grid.SelectedIndex := 1;
  Grid.EditorMode := True;
  Application.ProcessMessages;
  AssertTrue('o editor da célula abriu', Grid.InplaceEditor <> nil);
  // Escreve na célula, como quem digita, e passa para a linha de baixo
  TCustomEdit(Grid.InplaceEditor).Text := 'Conceição';
  Application.ProcessMessages;
  if Q.State = dsBrowse then
    Q.Edit;
  Grid.EditorMode := False;
  Q.Next;
  Application.ProcessMessages;
  AssertEquals('Conceição', Value('select nome from cliente where id = 1'));
  AssertEquals('João 2', Edit.Text);
end;

procedure TGridTest.InsertsAndDeletes;
begin
  Q.Append;
  Edit.Text := 'Novo';
  Application.ProcessMessages;
  Q.FieldByName('nome').AsString := Edit.Text;
  Q.Post;
  Application.ProcessMessages;
  AssertEquals(51, Q.FieldByName('id').AsInteger);
  AssertEquals('Novo', Grid.Columns[1].Field.AsString);
  Q.Delete;
  Application.ProcessMessages;
  AssertEquals('50', Value('select count(*) from cliente'));
  AssertEquals('João 50', Edit.Text);
end;

procedure TGridTest.ACachedEditWaits;
begin
  Q.Close;
  Q.CachedUpdates := True;
  Q.Open;
  Q.Edit;
  Q.FieldByName('saldo').AsCurrency := 99.9;
  Q.Post;
  Q.Next;
  Q.Delete;
  Application.ProcessMessages;
  AssertEquals('50', Value('select count(*) from cliente'));
  Q.ApplyUpdates;
  Application.ProcessMessages;
  AssertEquals('49', Value('select count(*) from cliente'));
  AssertEquals('99.9', Value('select saldo from cliente where id = 1').Replace(',', '.'));
  AssertEquals('João 3', Edit.Text);
end;

procedure TGridTest.AConflictKeepsTheGridUsable;
begin
  Q.OnConflict := @Conflict;
  Q.Edit;
  Q.FieldByName('nome').AsString := 'Meu';
  C.Execute('update cliente set nome = ''Deles'' where id = 1');
  Q.Post;
  Application.ProcessMessages;
  AssertEquals(1, FConflicts);
  AssertEquals('Deles', Edit.Text);
  Q.Next;
  AssertEquals('João 2', Edit.Text);
end;

procedure TGridTest.AMemTableWorksInTheGrid;
var
  T: TCDMemTable;
begin
  T := TCDMemTable.Create(Form);
  T.CopyFrom(Q);
  Source.DataSet := T;
  Application.ProcessMessages;
  AssertEquals('João 1', Edit.Text);
  T.IndexFieldNames := 'saldo desc';
  T.First;
  Application.ProcessMessages;
  AssertEquals('João 50', Edit.Text);
  // Apagar, com o registro marcado na grade, incluir e filtrar
  Grid.Options := Grid.Options + [dgMultiselect];
  Grid.SelectedRows.CurrentRowSelected := True;
  T.Delete;
  Application.ProcessMessages;
  AssertEquals('João 49', Edit.Text);
  T.Append;
  T.FieldByName('nome').AsString := 'Zé';
  T.FieldByName('saldo').AsFloat := 1000;
  T.Post;
  T.First;
  Application.ProcessMessages;
  AssertEquals('Zé', Edit.Text);
  T.Filter := 'saldo < 3';
  T.Filtered := True;
  Application.ProcessMessages;
  AssertEquals('João 2', Edit.Text);
  T.Refresh;
  T.EmptyTable;
  Application.ProcessMessages;
  AssertEquals('', Edit.Text);
end;

procedure TGridTest.ClosingEmptiesTheGrid;
begin
  C.Close;
  Application.ProcessMessages;
  AssertFalse(Q.Active);
  AssertEquals('', Edit.Text);
end;

var
  Runner: TTestRunner;
begin
  Application.Initialize;
  RegisterTest(TGridTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
