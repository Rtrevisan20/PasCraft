program TesteMemoria;

{$mode objfpc}{$H+}

{ Os testes da tabela na memória. Sai com código 1 se algum falhar. }

uses
  Classes, SysUtils, Variants, DB, fpcunit, testregistry, consoletestrunner,
  CraftDAC.Driver, CraftDAC.DB, CraftDAC.MemTable;

type
  { TMemTest }

  TMemTest = class(TTestCase)
  private
    FEvents: Integer;
    FFile: String;
    T, Other: TCDMemTable;
    procedure Add(const AName: String; AValue: Currency);
    procedure Count(DataSet: TDataSet);
    procedure Calculate(DataSet: TDataSet);
    function NewField(ATable: TCDMemTable; AClass: TFieldClass; const AName: String; ASize: Integer = 0): TField;
    procedure Define(ATable: TCDMemTable);
    procedure Refused(const AText: String; AMethod: TRunMethod);
    procedure BadFilter;
    procedure MixedOrder;
    procedure OpenTable;
    procedure CopyClosed;
    procedure LoadBroken;
    function Names: String;
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure OpensWithItsFields;
    procedure RefusesBadFields;
    procedure KeepsEveryType;
    procedure TextFitsByLetters;
    procedure CountsAutoInc;
    procedure SortsAndGoesBack;
    procedure FiltersAndLocates;
    procedure RefreshKeepsTheRecords;
    procedure CopiesAQuery;
    procedure CopiesIntoItsFields;
    procedure CopiesOnlyWhatTheSourceShows;
    procedure CopyDoesNotFireTheEvents;
    procedure EmptiesAndKeepsTheFields;
    procedure SavesAndLoads;
    procedure TheFileFollowsTheTable;
    procedure ABrokenFileIsKept;
    procedure ANewFieldReadsAnOldFile;
    procedure StreamsInAForm;
    procedure TheFormFieldsAreTheColumns;
    procedure CalculatesAndLooksUp;
    procedure FormFieldsStreamAndFollow;
    procedure ManyRecords;
  end;

  { TSaveTest }

  // As mudanças que vão para o banco de uma vez
  TSaveTest = class(TTestCase)
  private
    C: TCDConnection;
    FAction: TCDConflictAction;
    FConflicts, FEvents: Integer;
    Q: TCDQuery;
    T: TCDMemTable;
    procedure Answer(Sender: TObject; AConflict: ECDConflictError; var AAction: TCDConflictAction);
    procedure Count(DataSet: TDataSet);
    procedure FieldChanged(Sender: TField);
    procedure Fails(const AText: String; ATarget: TDataSet = nil);
    procedure Edit(AId: Integer; const AName: String);
    // Os registros do banco: id=nome;
    function Saved: String;
    function Shown: String;
  protected
    procedure SetUp; override;
    procedure TearDown; override;
  published
    procedure SavesOnlyWhatChanged;
    procedure AllOrNothing;
    procedure CancelsEverything;
    procedure ChangesThatUndoEachOther;
    procedure NoticesAConflict;
    procedure ARecordDeletedByOthers;
    procedure ShowsWhatTheDatabaseSaved;
    procedure KeepsEveryType;
    procedure AFilterDoesNotHideAChange;
    procedure CopiedRecordsCanBeNew;
    procedure InsideATransaction;
    procedure ClosedQueryWithValues;
    procedure SaysWhatIsMissing;
    procedure TwoColumnKey;
    procedure ManyChanges;
  end;

procedure TMemTest.SetUp;
begin
  FEvents := 0;
  FFile := GetTempDir + 'memória ação ' + IntToStr(GetProcessID) + '.dat';
  DeleteFile(FFile);
  T := TCDMemTable.Create(nil);
  T.Name := 'Itens';
  Other := TCDMemTable.Create(nil);
end;

procedure TMemTest.TearDown;
begin
  FreeAndNil(T);
  FreeAndNil(Other);
  DeleteFile(FFile);
end;

procedure TMemTest.Define(ATable: TCDMemTable);
begin
  ATable.FieldDefs.Add('id', ftAutoInc);
  ATable.FieldDefs.Add('nome', ftString, 5);
  ATable.FieldDefs.Add('valor', ftCurrency);
end;

procedure TMemTest.Add(const AName: String; AValue: Currency);
begin
  T.Append;
  T.FieldByName('nome').AsString := AName;
  T.FieldByName('valor').AsCurrency := AValue;
  T.Post;
end;

procedure TMemTest.Count(DataSet: TDataSet);
begin
  Inc(FEvents);
end;

function TMemTest.Names: String;
begin
  Result := '';
  T.First;
  while not T.EOF do
  begin
    Result := Result + T.FieldByName('nome').AsString + ' ';
    T.Next;
  end;
  Result := Trim(Result);
end;

procedure TMemTest.Refused(const AText: String; AMethod: TRunMethod);
begin
  try
    AMethod();
  except
    on E: ECDDatabaseError do
    begin
      AssertTrue(E.Message, Pos(AText, E.Message) > 0);
      Exit;
    end;
  end;
  Fail('devia recusar: ' + AText);
end;

procedure TMemTest.BadFilter;
begin
  T.Filter := 'nada > 1';
end;

procedure TMemTest.MixedOrder;
begin
  T.IndexFieldNames := 'valor desc; nome';
end;

procedure TMemTest.OpenTable;
begin
  T.Open;
end;

procedure TMemTest.CopyClosed;
begin
  T.CopyFrom(Other);
end;

procedure TMemTest.LoadBroken;
begin
  T.LoadFromFile(FFile);
end;

procedure TMemTest.OpensWithItsFields;
begin
  Define(T);
  T.Open;
  AssertEquals(3, T.Fields.Count);
  AssertTrue(T.IsEmpty);
  Add('Ana', 1.5);
  AssertEquals('Ana', Names);
  // Fechar esvazia, e os campos podem mudar
  T.Close;
  T.FieldDefs.Add('obs', ftMemo);
  T.Open;
  AssertEquals(4, T.Fields.Count);
  AssertTrue(T.IsEmpty);
end;

procedure TMemTest.RefusesBadFields;
begin
  Refused('não tem campos', @OpenTable);
  T.FieldDefs.Add('nome', ftString, 0);
  Refused('quantas letras', @OpenTable);
  T.FieldDefs[0].Size := 5;
  T.FieldDefs.AddFieldDef.Name := 'novo';
  Refused('Escolha DataType', @OpenTable);
  T.FieldDefs[1].DataType := ftInteger;
  T.Open;
  AssertEquals(2, T.Fields.Count);
end;

procedure TMemTest.KeepsEveryType;
var
  Moment: TDateTime;
begin
  Moment := EncodeDate(2026, 12, 31) + EncodeTime(10, 20, 30, 0);
  T.FieldDefs.Add('a', ftString, 10);
  T.FieldDefs.Add('b', ftWideString, 10);
  T.FieldDefs.Add('c', ftInteger);
  T.FieldDefs.Add('d', ftLargeint);
  T.FieldDefs.Add('e', ftFloat);
  T.FieldDefs.Add('f', ftBCD, 4);
  T.FieldDefs.Add('g', ftFMTBcd, 6);
  T.FieldDefs.Add('h', ftBoolean);
  T.FieldDefs.Add('i', ftDate);
  T.FieldDefs.Add('j', ftDateTime);
  T.FieldDefs.Add('k', ftMemo);
  T.FieldDefs.Add('l', ftBlob);
  T.FieldDefs.Add('m', ftSmallint);
  T.FieldDefs.Add('n', ftTime);
  T.Open;
  T.Append;
  T.FieldByName('a').AsString := 'coração';
  T.FieldByName('b').AsString := 'água';
  T.FieldByName('c').AsInteger := -7;
  T.FieldByName('d').AsLargeInt := 9007199254740993;
  T.FieldByName('e').AsFloat := 0.1;
  T.FieldByName('f').AsCurrency := 1234.5678;
  T.FieldByName('g').AsString := FloatToStr(12.345678);
  T.FieldByName('h').AsBoolean := True;
  T.FieldByName('i').AsDateTime := Trunc(Moment);
  T.FieldByName('j').AsDateTime := Moment;
  T.FieldByName('k').AsString := 'linha 1'#10'ação';
  T.FieldByName('l').AsString := #0#1#255;
  T.FieldByName('m').AsInteger := 3;
  T.Post;
  // Ida e volta pelo arquivo, e daí para outra tabela
  T.SaveToFile(FFile);
  Other.LoadFromFile(FFile);
  AssertEquals(1, Other.RecordCount);
  AssertEquals('coração', Other.FieldByName('a').AsString);
  AssertEquals('água', Other.FieldByName('b').AsString);
  AssertEquals(-7, Other.FieldByName('c').AsInteger);
  AssertTrue(Other.FieldByName('d').AsLargeInt = 9007199254740993);
  AssertTrue(Other.FieldByName('e').AsFloat = 0.1);
  AssertTrue(Other.FieldByName('f').AsCurrency = 1234.5678);
  AssertEquals(FloatToStr(12.345678), Other.FieldByName('g').AsString);
  AssertTrue(Other.FieldByName('h').AsBoolean);
  AssertTrue(Other.FieldByName('i').AsDateTime = Trunc(Moment));
  AssertTrue(Abs(Other.FieldByName('j').AsDateTime - Moment) < 1 / 86400);
  AssertEquals('linha 1'#10'ação', Other.FieldByName('k').AsString);
  AssertEquals(3, TBlobField(Other.FieldByName('l')).BlobSize);
  AssertEquals(3, Other.FieldByName('m').AsInteger);
  AssertTrue(Other.FieldByName('n').IsNull);
end;

procedure TMemTest.TextFitsByLetters;
begin
  Define(T);
  T.Open;
  Add('ãéíõç', 1);
  AssertEquals('ãéíõç', T.FieldByName('nome').AsString);
  T.SaveToFile(FFile);
  Other.LoadFromFile(FFile);
  AssertEquals('ãéíõç', Other.FieldByName('nome').AsString);
  AssertEquals(5, Other.FieldByName('nome').Size);
end;

procedure TMemTest.CountsAutoInc;
begin
  Define(T);
  T.Open;
  Add('a', 1);
  Add('b', 1);
  AssertEquals(2, T.FieldByName('id').AsInteger);
  Other.CopyFrom(T);
  AssertEquals(1, Other.FieldByName('id').AsInteger);
  // Continua depois do maior que veio
  Other.Append;
  AssertEquals(3, Other.FieldByName('id').AsInteger);
  Other.Cancel;
end;

procedure TMemTest.SortsAndGoesBack;
begin
  Define(T);
  T.Open;
  Add('b', 1);
  Add('c', 2);
  Add('a', 2);
  T.IndexFieldNames := 'nome';
  AssertEquals('a b c', Names);
  T.IndexFieldNames := 'valor; nome';
  AssertEquals('b a c', Names);
  T.IndexFieldNames := 'valor desc; nome desc';
  AssertEquals('c a b', Names);
  {$IF FPC_FULLVERSION < 30204}
  Refused('não mistura', @MixedOrder);
  AssertEquals('a ordem de antes continua', 'c a b', Names);
  T.IndexFieldNames := 'nome';
  Add('b2', 2);
  AssertEquals('a b b2 c', Names);
  T.IndexFieldNames := '';
  AssertEquals('b c a b2', Names);
  Exit;
  {$ENDIF}
  MixedOrder;
  AssertEquals('a c b', Names);
  // Um registro novo entra no lugar certo
  Add('b2', 2);
  AssertEquals('a b2 c b', Names);
  T.IndexFieldNames := '';
  AssertEquals('b c a b2', Names);
end;

procedure TMemTest.FiltersAndLocates;
begin
  Define(T);
  T.Open;
  Add('Ana', 1);
  Add('Bia', 20);
  Add('Caio', 30);
  T.Filter := 'valor > 10';
  T.Filtered := True;
  AssertEquals('Bia Caio', Names);
  T.Filter := 'valor >= 1 and nome = ''Ana''';
  AssertEquals('Ana', Names);
  Add('ãéíõç', 5);
  T.Filter := 'nome = ''ãéíõç''';
  AssertEquals('ãéíõç', Names);
  T.Delete;
  T.Filter := 'nome = ''A*''';
  AssertEquals('Ana', Names);
  Refused('não existe', @BadFilter);
  AssertEquals('o filtro de antes continua', 'Ana', Names);
  T.Filter := 'valor > 10';
  T.SaveToFile(FFile);
  Other.LoadFromFile(FFile);
  AssertEquals('o filtro não vale para o arquivo', 3, Other.RecordCount);
  AssertEquals('Bia Caio', Names);
  T.Filtered := False;
  AssertTrue(T.Locate('nome', 'bia', [loCaseInsensitive]));
  AssertEquals(20.0, T.FieldByName('valor').AsFloat);
end;

procedure TMemTest.RefreshKeepsTheRecords;
begin
  Define(T);
  T.Open;
  Add('a', 1);
  Add('b', 2);
  T.Refresh;
  AssertEquals('a b', Names);
end;

procedure TMemTest.CopiesAQuery;
var
  C: TCDConnection;
  Q: TCDQuery;
begin
  C := TCDConnection.Create(nil);
  Q := TCDQuery.Create(nil);
  try
    C.DatabaseName := ':memory:';
    C.Execute('create table p (id integer primary key, nome varchar(5) not null, preco numeric(10,2), obs text)');
    C.Execute('insert into p (nome, preco, obs) values (''ãéíõç'', 10.25, ''ação''), (''b'', null, null)');
    Q.Connection := C;
    Q.SQL.Text := 'select * from p order by id';
    Q.Open;
    Q.Next;
    T.CopyFrom(Q);
    AssertEquals('a consulta fica onde estava', 2, Q.FieldByName('id').AsInteger);
    // Outra consulta traz outros campos
    Q.Close;
    Q.SQL.Text := 'select nome, preco * 2 as dobro, obs from p order by id';
    Q.Open;
    AssertEquals('ãéíõç b', Names);
    T.CopyFrom(Q);
    AssertTrue(T.FindField('id') = nil);
    AssertEquals(20.5, T.FieldByName('dobro').AsFloat);
    AssertEquals('ação', T.FieldByName('obs').AsString);
    T.Next;
    AssertTrue(T.FieldByName('dobro').IsNull);
  finally
    Q.Free;
    C.Free;
  end;
  // Continua sem o banco
  AssertEquals('ãéíõç b', Names);
end;

procedure TMemTest.CopiesIntoItsFields;
begin
  Define(T);
  T.Open;
  Add('velho', 1);
  Other.FieldDefs.Add('nome', ftString, 5);
  Other.FieldDefs.Add('extra', ftInteger);
  Other.Open;
  Other.AppendRecord(['novo', 1]);
  T.CopyFrom(Other, True);
  AssertEquals('velho novo', Names);
  T.CopyFrom(Other);
  AssertEquals('novo', Names);
  AssertEquals('os campos são os dela', 3, T.Fields.Count);
  AssertTrue(T.FindField('extra') = nil);
  Other.Close;
  Refused('já aberta', @CopyClosed);
end;

procedure TMemTest.CopiesOnlyWhatTheSourceShows;
begin
  Define(T);
  T.Open;
  Add('b', 2);
  Add('a', 2);
  Add('c', 1);
  T.IndexFieldNames := 'nome';
  T.Filter := 'valor = 2';
  T.Filtered := True;
  Other.CopyFrom(T);
  AssertEquals(2, Other.RecordCount);
  AssertEquals('a', Other.FieldByName('nome').AsString);
end;

procedure TMemTest.CopyDoesNotFireTheEvents;
begin
  Define(T);
  T.Open;
  Add('a', 1);
  Other.BeforePost := @Count;
  Other.AfterPost := @Count;
  Other.OnNewRecord := @Count;
  Other.AfterInsert := @Count;
  Other.CopyFrom(T);
  AssertEquals(0, FEvents);
  Other.Append;
  Other.FieldByName('nome').AsString := 'b';
  Other.Post;
  AssertEquals(4, FEvents);
end;

procedure TMemTest.EmptiesAndKeepsTheFields;
var
  Field: TField;
begin
  Define(T);
  T.Open;
  Field := T.FieldByName('nome');
  Add('a', 1);
  T.EmptyTable;
  AssertTrue(T.IsEmpty);
  AssertSame(Field, T.FieldByName('nome'));
  Add('b', 1);
  AssertEquals('b', Field.AsString);
  AssertEquals(1, T.FieldByName('id').AsInteger);
end;

procedure TMemTest.SavesAndLoads;
begin
  Define(T);
  T.Open;
  Add('a', 1);
  Add('segre', 2);
  T.Delete;
  T.SaveToFile(FFile);
  with TStringList.Create do
  try
    LoadFromFile(FFile);
    AssertEquals('o apagado ficou no arquivo', 0, Pos('segre', Text));
  finally
    Free;
  end;
  AssertEquals('a', Names);
  AssertFalse(FileExists(FFile + '.tmp'));
end;

procedure TMemTest.TheFileFollowsTheTable;
begin
  Define(T);
  T.FileName := FFile;
  // Na primeira vez o arquivo ainda não existe
  T.Open;
  Add('a', 1);
  Add('b', 2);
  T.Close;
  T.AfterOpen := @Count;
  T.Open;
  AssertEquals(1, FEvents);
  AssertEquals('a b', Names);
  AssertEquals(2, T.FieldByName('id').AsInteger);
  Add('c', 3);
  AssertEquals(3, T.FieldByName('id').AsInteger);
  // Destruir também grava
  FreeAndNil(T);
  Other.FileName := FFile;
  Other.Open;
  AssertEquals(3, Other.RecordCount);
end;

procedure TMemTest.ABrokenFileIsKept;
begin
  with TStringList.Create do
  try
    Text := 'isto não é uma tabela';
    SaveToFile(FFile);
  finally
    Free;
  end;
  Define(T);
  Refused('Não foi possível ler', @LoadBroken);
  T.FileName := FFile;
  Refused('Não foi possível ler', @OpenTable);
  AssertFalse(T.Active);
  T.Close;
  with TStringList.Create do
  try
    LoadFromFile(FFile);
    AssertEquals('isto não é uma tabela', Trim(Text));
  finally
    Free;
  end;
end;

procedure TMemTest.ANewFieldReadsAnOldFile;
begin
  Define(Other);
  Other.FileName := FFile;
  Other.Open;
  Other.AppendRecord([nil, 'a', 1]);
  Other.Close;
  Define(T);
  T.FieldDefs.Add('novo', ftInteger);
  T.FileName := FFile;
  T.Open;
  AssertEquals('a', Names);
  AssertTrue(T.FieldByName('novo').IsNull);
end;

function TMemTest.NewField(ATable: TCDMemTable; AClass: TFieldClass; const AName: String;
  ASize: Integer): TField;
begin
  Result := AClass.Create(ATable.Owner);
  Result.Name := ATable.Name + AName;
  Result.FieldName := AName;
  if ASize > 0 then
    Result.Size := ASize;
  Result.DataSet := ATable;
end;

procedure TMemTest.Calculate(DataSet: TDataSet);
begin
  DataSet.FieldByName('Total').AsFloat := DataSet.FieldByName('Valor').AsFloat * 2;
  if DataSet.FindField('Guardado') <> nil then
    DataSet.FieldByName('Guardado').AsFloat := DataSet.FieldByName('Valor').AsFloat * 3;
end;

procedure TMemTest.TheFormFieldsAreTheColumns;
var
  Extra: TField;
begin
  // Uma definição com o mesmo nome segue o campo, e as outras continuam
  T.FieldDefs.Add('nome', ftInteger);
  T.FieldDefs.Add('Antigo', ftInteger);
  NewField(T, TStringField, 'Nome', 5);
  NewField(T, TCurrencyField, 'Valor');
  T.Open;
  AssertEquals(3, T.FieldDefs.Count);
  AssertEquals(2, T.Fields.Count);
  T.AppendRecord(['ãéíõç', 10.5]);
  AssertEquals('ãéíõç', T.FieldByName('Nome').AsString);
  T.Close;
  AssertEquals('só a que não é de um campo', 1, T.FieldDefs.Count);
  // Apagar o primeiro e trocar o nome do outro não deixa nada para trás
  T.FieldByName('Nome').Free;
  T.FieldByName('Valor').FieldName := 'Preço';
  Extra := NewField(T, TStringField, 'Obs', 10);
  T.Open;
  AssertEquals(3, T.FieldDefs.Count);
  T.AppendRecord([7, 'olá']);
  T.AppendRecord([3, 'fim']);
  AssertEquals('fim', Extra.AsString);
  T.IndexFieldNames := 'Preço';
  T.First;
  AssertEquals('fim', Extra.AsString);
  T.Filter := 'Obs = ' + QuotedStr('olá');
  T.Filtered := True;
  AssertEquals(7, T.FieldByName('Preço').AsInteger);
end;

procedure TMemTest.CalculatesAndLooksUp;
var
  Source: TCDMemTable;
  Look: TField;
  Name: String;
begin
  NewField(Other, TIntegerField, 'Id');
  NewField(Other, TStringField, 'Cidade', 20);
  Other.Open;
  Other.AppendRecord([1, 'São Paulo']);
  Other.AppendRecord([2, 'Belém']);
  NewField(T, TCurrencyField, 'Valor');
  NewField(T, TIntegerField, 'IdCidade');
  NewField(T, TFloatField, 'Total').FieldKind := fkCalculated;
  NewField(T, TFloatField, 'Guardado').FieldKind := fkInternalCalc;
  Look := NewField(T, TStringField, 'Cidade', 20);
  Look.FieldKind := fkLookup;
  Look.LookupDataSet := Other;
  Look.LookupKeyFields := 'Id';
  Look.LookupResultField := 'Cidade';
  Look.KeyFields := 'IdCidade';
  T.OnCalcFields := @Calculate;
  T.Open;
  AssertEquals(3, T.FieldDefs.Count);
  T.Append;
  T.FieldByName('Valor').AsFloat := 10;
  T.FieldByName('IdCidade').AsInteger := 2;
  T.Post;
  T.Append;
  T.FieldByName('Valor').AsFloat := 5;
  T.FieldByName('IdCidade').AsInteger := 1;
  T.Post;
  T.First;
  AssertEquals(20, T.FieldByName('Total').AsInteger);
  AssertEquals(30, T.FieldByName('Guardado').AsInteger);
  AssertEquals('Belém', Look.AsString);
  T.IndexFieldNames := 'Guardado';
  T.First;
  AssertEquals('São Paulo', Look.AsString);
  T.IndexFieldNames := '';
  Name := GetTempFileName('', 'pc' + IntToStr(GetProcessID));
  Source := TCDMemTable.Create(nil);
  try
    T.SaveToFile(Name);
    T.EmptyTable;
    T.LoadFromFile(Name);
    AssertEquals(2, T.RecordCount);
    AssertEquals('Belém', Look.AsString);
    AssertEquals(20, T.FieldByName('Total').AsInteger);
    // Quem copia fica com o valor do momento
    Source.CopyFrom(T);
    AssertEquals('Belém', Source.FieldByName('Cidade').AsString);
  finally
    Source.Free;
    DeleteFile(Name);
  end;
end;

procedure TMemTest.FormFieldsStreamAndFollow;
var
  Form, Copy: TDataModule;
  Stream: TMemoryStream;
  Pass: Integer;
begin
  Form := TDataModule.CreateNew(nil);
  FreeAndNil(T);
  T := TCDMemTable.Create(Form);
  T.Name := 'Itens';
  NewField(T, TStringField, 'Nome', 5);
  NewField(T, TBCDField, 'Valor').Size := 2;
  RegisterClasses([TStringField, TBCDField, TCDMemTable]);
  // Na segunda volta há também uma definição solta, e todas vão para o arquivo
  for Pass := 1 to 2 do
  begin
    T.Open;
    Copy := TDataModule.CreateNew(nil);
    Stream := TMemoryStream.Create;
    try
      Stream.WriteComponent(Form);
      Stream.Position := 0;
      Stream.ReadComponent(Copy);
      with Copy.FindComponent('Itens') as TCDMemTable do
      begin
        AssertTrue(Active);
        AssertEquals(2, Fields.Count);
        AssertEquals(1 + Pass, FieldDefs.Count);
        AssertTrue(Copy.FindComponent('ItensNome') = FieldByName('Nome'));
        AppendRecord(['ãéíõç', 1.25]);
        AssertEquals('ãéíõç', FieldByName('Nome').AsString);
        AssertEquals(1.25, FieldByName('Valor').AsFloat, 0.001);
        Close;
        AssertEquals(Pass - 1, FieldDefs.Count);
      end;
    finally
      Stream.Free;
      Copy.Free;
    end;
    T.Close;
    if Pass = 1 then
      T.FieldDefs.Add('Solta', ftInteger);
  end;
  T := nil;
  Form.Free;
end;

procedure TMemTest.StreamsInAForm;
var
  Form, Copy: TDataModule;
  Stream: TMemoryStream;
begin
  // Com um dono, como em um formulário: os campos criados ao abrir não vão para o .lfm
  Form := TDataModule.CreateNew(nil);
  Copy := TDataModule.CreateNew(nil);
  FreeAndNil(T);
  FreeAndNil(Other);
  T := TCDMemTable.Create(Form);
  T.Name := 'Itens';
  Define(T);
  T.IndexFieldNames := 'nome desc';
  T.Open;
  Stream := TMemoryStream.Create;
  try
    Stream.WriteComponent(Form);
    Stream.Position := 0;
    Stream.ReadComponent(Copy);
  finally
    Stream.Free;
  end;
  Other := Copy.FindComponent('Itens') as TCDMemTable;
  AssertTrue(Other.Active);
  AssertEquals(3, Other.Fields.Count);
  AssertEquals(5, Other.FieldByName('nome').Size);
  AssertEquals('nome DESC', Other.IndexFieldNames);
  Other.Append;
  Other.FieldByName('nome').AsString := 'ãéíõç';
  Other.Post;
  AssertEquals('ãéíõç', Other.FieldByName('nome').AsString);
  T := nil;
  Other := nil;
  Form.Free;
  Copy.Free;
end;

procedure TMemTest.ManyRecords;
var
  I: Integer;
  Few, Many: QWord;

  function Fill(ACount: Integer): QWord;
  var
    I: Integer;
  begin
    T.EmptyTable;
    Result := GetTickCount64;
    for I := 1 to ACount do
      Add('n' + IntToStr(I mod 1000), I);
    Result := GetTickCount64 - Result;
  end;

begin
  Define(T);
  T.Open;
  T.DisableControls;
  Few := Fill(10000);
  Many := Fill(40000);
  WriteLn('10 mil registros: ', Few, ' ms; 40 mil: ', Many, ' ms');
  // Um limite em segundos falharia em um computador ocupado
  AssertTrue('o tempo cresce mais que os registros', Many < 10 * (Few + 20));
  T.EmptyTable;
  for I := 1 to 20000 do
    Add('n' + IntToStr(I mod 1000), I);
  Other.CopyFrom(T);
  T.SaveToFile(FFile);
  T.IndexFieldNames := 'nome';
  T.EnableControls;
  AssertEquals(20000, Other.RecordCount);
  // Editar e apagar bastante também não perde nada
  T.IndexFieldNames := '';
  T.First;
  for I := 1 to 3000 do
    T.Delete;
  AssertEquals(17000, T.RecordCount);
  AssertEquals(3001, T.FieldByName('id').AsInteger);
  T.Edit;
  T.FieldByName('nome').AsString := 'ção';
  T.Post;
  AssertTrue(T.Locate('id', 3001, []));
  AssertEquals('ção', T.FieldByName('nome').AsString);
end;

{ TSaveTest }

procedure TSaveTest.SetUp;
begin
  C := TCDConnection.Create(nil);
  C.DatabaseName := ':memory:';
  C.Execute('create table item (id integer primary key autoincrement, nome varchar(20) not null unique, '
    + 'preco numeric(10,2) default 7.5, foto blob, d datetime)');
  C.Execute('insert into item (id, nome, preco) values (1, ''a'', 1), (2, ''b'', 2), (3, ''c'', 3)');
  Q := TCDQuery.Create(nil);
  Q.Name := 'Consulta';
  Q.Connection := C;
  Q.SQL.Text := 'select * from item order by id';
  Q.Open;
  T := TCDMemTable.Create(nil);
  T.Name := 'Itens';
  T.CopyFrom(Q);
  FAction := caStop;
  FConflicts := 0;
  FEvents := 0;
end;

procedure TSaveTest.TearDown;
begin
  FreeAndNil(T);
  FreeAndNil(Q);
  FreeAndNil(C);
end;

procedure TSaveTest.Answer(Sender: TObject; AConflict: ECDConflictError; var AAction: TCDConflictAction);
begin
  Inc(FConflicts);
  AAction := FAction;
end;

procedure TSaveTest.Count(DataSet: TDataSet);
begin
  Inc(FEvents);
end;

procedure TSaveTest.FieldChanged(Sender: TField);
begin
  Inc(FEvents);
end;

procedure TSaveTest.Fails(const AText: String; ATarget: TDataSet);
begin
  if ATarget = nil then
    ATarget := Q;
  try
    T.ApplyUpdates(ATarget);
  except
    on E: ECDDatabaseError do
    begin
      AssertTrue(E.Message, (AText = '') or (Pos(AText, E.Message) > 0));
      AssertFalse('sobrou uma transação', C.InTransaction);
      Exit;
    end;
  end;
  Fail('Gravou sem o erro: ' + AText);
end;

procedure TSaveTest.Edit(AId: Integer; const AName: String);
begin
  AssertTrue(T.Locate('id', AId, []));
  T.Edit;
  T.FieldByName('nome').AsString := AName;
  T.Post;
end;

function TSaveTest.Saved: String;
var
  R: TCDQuery;
begin
  Result := '';
  R := TCDQuery.Create(nil);
  try
    R.Connection := C;
    R.Open('select id, nome from item order by id');
    while not R.EOF do
    begin
      Result := Result + R.Fields[0].AsString + '=' + R.Fields[1].AsString + ';';
      R.Next;
    end;
  finally
    R.Free;
  end;
end;

function TSaveTest.Shown: String;
begin
  Result := '';
  T.First;
  while not T.EOF do
  begin
    Result := Result + T.FieldByName('id').AsString + '=' + T.FieldByName('nome').AsString + ';';
    T.Next;
  end;
end;

procedure TSaveTest.SavesOnlyWhatChanged;
begin
  AssertEquals(0, T.ChangeCount);
  AssertEquals(Ord(usUnmodified), Ord(T.UpdateStatus));
  C.Execute('create table visto (id integer)');
  C.Execute('create trigger ver after update on item begin insert into visto values (new.id); end');
  Edit(2, 'maçã');
  AssertEquals(Ord(usModified), Ord(T.UpdateStatus));
  T.Locate('id', 1, []);
  T.Delete;
  // Outra pessoa já usou o número 4, que é o que a tabela daria
  C.Execute('insert into item (id, nome) values (4, ''z'')');
  T.Append;
  AssertEquals(4, T.FieldByName('id').AsInteger);
  T.FieldByName('nome').AsString := 'novo';
  T.Post;
  AssertEquals(Ord(usInserted), Ord(T.UpdateStatus));
  AssertEquals(3, T.ChangeCount);
  AssertEquals('ainda não foi para o banco', '1=a;2=b;3=c;4=z;', Saved);
  T.AfterPost := @Count;
  T.BeforeEdit := @Count;
  T.AfterScroll := @Count;
  T.FieldByName('nome').OnChange := @FieldChanged;
  T.ApplyUpdates(Q);
  AssertEquals('os eventos são de quem digita', 0, FEvents);
  AssertEquals('2=maçã;3=c;4=z;5=novo;', Saved);
  AssertEquals('continua no registro', 5, T.FieldByName('id').AsInteger);
  AssertEquals('2=maçã;3=c;5=novo;', Shown);
  AssertEquals(0, T.ChangeCount);
  AssertEquals(1, Integer(C.Execute('delete from visto')));
  // De novo, a partir do que ficou
  T.ApplyUpdates(Q);
  Edit(5, 'outro');
  T.ApplyUpdates(Q);
  AssertEquals('2=maçã;3=c;4=z;5=outro;', Saved);
end;

procedure TSaveTest.AllOrNothing;
begin
  T.Locate('id', 1, []);
  T.Delete;
  T.AppendRecord([Null, 'x']);
  T.AppendRecord([Null, 'c']);
  T.AppendRecord([Null, 'y']);
  T.First;
  Fails('');
  AssertEquals('1=a;2=b;3=c;', Saved);
  AssertEquals(4, T.ChangeCount);
  AssertEquals('para no registro do erro', 'c', T.FieldByName('nome').AsString);
  AssertEquals(Ord(usInserted), Ord(T.UpdateStatus));
  // Corrige e tenta de novo
  T.Edit;
  T.FieldByName('nome').AsString := 'certo';
  T.Post;
  T.ApplyUpdates(Q);
  AssertEquals('2=b;3=c;4=x;5=certo;6=y;', Saved);
  AssertEquals(Saved, Shown);
end;

procedure TSaveTest.CancelsEverything;
begin
  T.IndexFieldNames := 'id';
  Edit(2, 'mudou');
  Edit(2, 'de novo');
  Edit(1, 'some');
  T.Delete;
  T.AppendRecord([Null, 'novo']);
  T.Edit;
  T.CancelUpdates;
  AssertEquals(0, T.ChangeCount);
  AssertEquals('1=a;2=b;3=c;', Shown);
  T.ApplyUpdates(Q);
  AssertEquals('1=a;2=b;3=c;', Saved);
  T.CancelUpdates;
  AssertEquals('1=a;2=b;3=c;', Shown);
end;

procedure TSaveTest.ChangesThatUndoEachOther;
begin
  T.AppendRecord([Null, 'novo']);
  T.Delete;
  AssertEquals(0, T.ChangeCount);
  Edit(2, 'x');
  Edit(2, 'b');
  // O nome de um apagado pode ir para um novo
  T.Locate('id', 1, []);
  T.Delete;
  T.AppendRecord([Null, 'a']);
  T.ApplyUpdates(Q);
  AssertEquals('2=b;3=c;4=a;', Saved);
  // Esvaziar não é apagar no banco
  T.EmptyTable;
  AssertEquals(0, T.ChangeCount);
  T.ApplyUpdates(Q);
  AssertEquals('2=b;3=c;4=a;', Saved);
end;

procedure TSaveTest.NoticesAConflict;
begin
  Edit(2, 'meu');
  Edit(3, 'livre');
  C.Execute('update item set nome = ''deles'', preco = 9 where id = 2');
  Fails('Outra pessoa mudou');
  AssertEquals('1=a;2=deles;3=c;', Saved);
  AssertEquals(2, T.ChangeCount);
  AssertEquals(2, T.FieldByName('id').AsInteger);
  Q.OnConflict := @Answer;
  FAction := caKeepTheirs;
  T.ApplyUpdates(Q);
  AssertEquals(1, FConflicts);
  AssertEquals('1=a;2=deles;3=livre;', Saved);
  AssertEquals('1=a;2=deles;3=livre;', Shown);
  T.Locate('id', 2, []);
  AssertEquals(9.0, T.FieldByName('preco').AsFloat);
  Edit(2, 'meu');
  C.Execute('update item set nome = ''de novo'' where id = 2');
  FAction := caKeepMine;
  T.ApplyUpdates(Q);
  AssertEquals('1=a;2=meu;3=livre;', Saved);
  // Sem conferir, vale só o que esta pessoa mudou
  Q.DetectConflicts := False;
  Edit(2, 'por cima');
  C.Execute('update item set nome = ''x'', preco = 55 where id = 2');
  T.ApplyUpdates(Q);
  AssertEquals('1=a;2=por cima;3=livre;', Saved);
  T.Locate('id', 2, []);
  AssertEquals(55.0, T.FieldByName('preco').AsFloat);
end;

procedure TSaveTest.ARecordDeletedByOthers;
begin
  T.Locate('id', 1, []);
  T.Delete;
  C.Execute('delete from item where id = 1');
  Fails('');
  Q.OnConflict := @Answer;
  FAction := caKeepMine;
  // Já não existe, como a pessoa queria
  T.ApplyUpdates(Q);
  AssertEquals('2=b;3=c;', Saved);
  Edit(2, 'x');
  C.Execute('delete from item where id = 2');
  Fails('');
  AssertEquals(1, T.ChangeCount);
end;

procedure TSaveTest.ShowsWhatTheDatabaseSaved;
begin
  T.FieldByName('id').ReadOnly := True;
  T.Append;
  T.FieldByName('nome').AsString := 'novo';
  T.Post;
  AssertTrue(T.FieldByName('preco').IsNull);
  T.ApplyUpdates(Q);
  AssertEquals('o valor padrão do banco', 7.5, T.FieldByName('preco').AsFloat);
  AssertTrue(T.FieldByName('id').ReadOnly);
  // E ele não vira um conflito depois
  T.Edit;
  T.FieldByName('preco').AsFloat := 8.25;
  T.Post;
  T.ApplyUpdates(Q);
  Q.Refresh;
  AssertTrue(Q.Locate('nome', 'novo', []));
  AssertEquals(8.25, Q.FieldByName('preco').AsFloat);
end;

procedure TSaveTest.KeepsEveryType;
var
  Bytes: TBytes;
  I: Integer;
  Moment: TDateTime;
begin
  SetLength(Bytes, 600);
  for I := 0 to High(Bytes) do
    Bytes[I] := I mod 256;
  Moment := EncodeDate(2026, 12, 31) + EncodeTime(14, 30, 15, 0);
  Edit(1, 'ção "aspas" ''x''');
  T.Edit;
  T.FieldByName('foto').AsBytes := Bytes;
  T.FieldByName('d').AsDateTime := Moment;
  T.FieldByName('preco').AsFloat := 1234.56;
  T.Post;
  T.ApplyUpdates(Q);
  Q.Refresh;
  Q.Locate('id', 1, []);
  AssertEquals('ção "aspas" ''x''', Q.FieldByName('nome').AsString);
  AssertEquals(1234.56, Q.FieldByName('preco').AsFloat, 0.0001);
  AssertEquals(Moment, Q.FieldByName('d').AsDateTime, 1 / 86400 / 10);
  AssertEquals(600, Length(Q.FieldByName('foto').AsBytes));
  AssertTrue(CompareMem(@Bytes[0], @Q.FieldByName('foto').AsBytes[0], 600));
  // Voltar atrás também devolve a imagem
  T.Locate('id', 1, []);
  T.Edit;
  T.FieldByName('foto').Clear;
  T.Post;
  T.CancelUpdates;
  AssertEquals(600, Length(T.FieldByName('foto').AsBytes));
  // E um valor pode ficar vazio
  T.Edit;
  T.FieldByName('foto').Clear;
  T.FieldByName('d').Clear;
  T.Post;
  T.ApplyUpdates(Q);
  Q.Refresh;
  Q.Locate('id', 1, []);
  AssertTrue(Q.FieldByName('foto').IsNull and Q.FieldByName('d').IsNull);
end;

procedure TSaveTest.AFilterDoesNotHideAChange;
begin
  T.Filter := 'nome = ''b''';
  T.Filtered := True;
  T.Edit;
  // Ao gravar, o registro já não passa no filtro
  T.FieldByName('nome').AsString := 'fora';
  T.Post;
  AssertTrue(T.IsEmpty);
  AssertEquals(1, T.ChangeCount);
  T.ApplyUpdates(Q);
  AssertTrue(T.Filtered);
  AssertEquals('1=a;2=fora;3=c;', Saved);
end;

procedure TSaveTest.CopiedRecordsCanBeNew;
var
  Other: TCDMemTable;
begin
  Other := TCDMemTable.Create(nil);
  try
    Other.CopyFrom(T);
    Other.Delete;
    Other.First;
    Other.Edit;
    Other.FieldByName('id').AsInteger := 40;
    Other.FieldByName('nome').AsString := 'importado';
    Other.Post;
    Other.Next;
    Other.Delete;
    T.CopyFrom(Other, True);
  finally
    Other.Free;
  end;
  AssertEquals(1, T.ChangeCount);
  T.ApplyUpdates(Q);
  // O número copiado é o que a pessoa quer
  AssertEquals('1=a;2=b;3=c;40=importado;', Saved);
end;

procedure TSaveTest.InsideATransaction;
begin
  C.StartTransaction;
  Edit(1, 'x');
  T.ApplyUpdates(Q);
  AssertTrue(C.InTransaction);
  T.AppendRecord([Null, 'b']);
  try
    T.ApplyUpdates(Q);
    Fail('Gravou um nome repetido');
  except
    on ECDDatabaseError do;
  end;
  AssertTrue('a de fora continua', C.InTransaction);
  C.Commit;
  AssertEquals('1=x;2=b;3=c;', Saved);
end;

procedure TSaveTest.ClosedQueryWithValues;
var
  Never: TCDQuery;
begin
  Q.Open('select id, nome from item where id <= :id order by id', [2]);
  T.CopyFrom(Q);
  Q.Close;
  Edit(2, 'fechada');
  T.ApplyUpdates(Q);
  AssertFalse(Q.Active);
  AssertEquals('1=a;2=fechada;3=c;', Saved);
  Never := TCDQuery.Create(nil);
  try
    Never.Connection := C;
    Never.SQL.Text := 'select * from item where id = :id';
    Edit(2, 'nunca aberta');
    T.ApplyUpdates(Never);
  finally
    Never.Free;
  end;
  AssertEquals('1=a;2=nunca aberta;3=c;', Saved);
end;

procedure TSaveTest.SaysWhatIsMissing;
begin
  Edit(1, 'x');
  Fails('TCDQuery', T);
  Q.Open('select a.id, a.nome from item a join item b on a.id = b.id');
  Fails('não é de uma tabela só');
  C.Execute('create table solta (id integer, nome varchar(9))');
  Q.Open('select * from solta');
  Fails('não tem chave primária');
  Q.Open('select nome from item');
  T.CopyFrom(Q);
  T.Edit;
  T.FieldByName('nome').AsString := 'y';
  T.Post;
  Fails('Falta o campo id');
  AssertEquals('1=a;2=b;3=c;', Saved);
end;

procedure TSaveTest.TwoColumnKey;
begin
  C.Execute('create table par (id integer, outro integer, valor varchar(9), primary key (id, outro))');
  C.Execute('insert into par values (1, 1, ''a''), (1, 2, ''b'')');
  Q.Open('select * from par order by outro');
  T.CopyFrom(Q);
  T.Last;
  T.Edit;
  T.FieldByName('valor').AsString := 'c';
  // A chave também pode mudar
  T.FieldByName('outro').AsInteger := 3;
  T.Post;
  T.AppendRecord([2, 1, 'd']);
  T.ApplyUpdates(Q);
  Q.Refresh;
  AssertEquals(3, Q.RecordCount);
  AssertTrue(Q.Locate('id;outro', VarArrayOf([1, 3]), []));
  AssertEquals('c', Q.FieldByName('valor').AsString);
  AssertTrue(Q.Locate('id;outro', VarArrayOf([2, 1]), []));
end;

procedure TSaveTest.ManyChanges;
var
  I: Integer;
  Start: QWord;
begin
  for I := 1 to 1000 do
    T.AppendRecord([Null, 'n' + IntToStr(I)]);
  Start := GetTickCount64;
  T.ApplyUpdates(Q);
  WriteLn('gravar mil registros: ', GetTickCount64 - Start, ' ms');
  Q.Refresh;
  AssertEquals(1003, Q.RecordCount);
end;

var
  Runner: TTestRunner;
begin
  // Como em um programa da LCL: textos em UTF-8
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  RegisterClass(TCDMemTable);
  RegisterTest(TMemTest);
  RegisterTest(TSaveTest);
  Runner := TTestRunner.Create(nil);
  Runner.Initialize;
  Runner.Run;
  Runner.Free;
end.
