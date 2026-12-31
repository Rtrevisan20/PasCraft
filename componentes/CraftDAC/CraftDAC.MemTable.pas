unit CraftDAC.MemTable;

{$mode objfpc}{$H+}

{ TCDMemTable: uma tabela na memória, sem banco.

  Os campos são os de FieldDefs, ou os de quem foi copiado com CopyFrom. Fechar a tabela esvazia, a
  menos que FileName diga onde guardar os registros. }

interface

uses
  Classes, SysUtils, DB, BufDataset, bufdataset_parser, dbf_prsdef, CraftDAC.Driver;

type
  { TCDFieldDef }

  // O texto é sempre UTF-8, e Size conta letras em vez de bytes
  TCDFieldDef = class(TFieldDef)
  public
    constructor Create(ACollection: TCollection); override;
  end;

  { TCDFieldDefs }

  TCDFieldDefs = class(TFieldDefs)
  protected
    class function FieldDefClass: TFieldDefClass; override;
    procedure Update(AItem: TCollectionItem); override; overload;
  end;

  { TCDFilter }

  // O filtro do FPC, que sozinho não conhece moeda nem texto com acento
  TCDFilter = class(TBufDatasetParser)
  private
    FValues: TList;
  protected
    procedure HandleUnknownVariable(VarName: String); override;
  public
    constructor Create(ADataSet: TDataSet; const AText: String);
    destructor Destroy; override;
    // Se o registro que o TDataSet está filtrando passa
    function Accepts: Boolean;
  end;

  { TCDMemTable }

  TCDMemTable = class(TBufDataset)
  private
    FDeleted: TFPList;
    FFilter: TCDFilter;
    FFilterText: String;
    FCopied: Boolean;       // os campos vieram de um CopyFrom, e o próximo pode trocá-los
    FCopying: Boolean;
    FFileName: String;
    FFormFields: TStringList; // as definições que vieram dos campos do formulário, com ela aberta
    FKeepFields: Boolean;
    FNextID: Integer;
    FOrder: String;
    FOwnFields: Boolean;    // os campos foram criados ao abrir, e somem ao fechar
    FPending: TBufDataset;  // o que veio do arquivo e ainda não está na tabela
    FSettingFields: Boolean;
    FWantActive: Boolean;
    procedure Append(ASource: TDataSet);
    procedure CheckFields;
    procedure CheckOrder(const AOrder: String);
    procedure ChooseActive(AValue: Boolean);
    procedure DropFormFields;
    procedure FieldsChanged;
    function GetActive: Boolean;
    procedure Preview;
    procedure SetOrder(const AValue: String);
    procedure SetFilter(const AValue: String);
    function StoreFieldDefs: Boolean;
    procedure TakeFields(ASource: TDataSet);
    procedure TakeFormFields;
  protected
    procedure CreateFields; override;
    class function FieldDefsClass: TFieldDefsClass; override;
    procedure DoAfterInsert; override;
    procedure DoAfterOpen; override;
    procedure DoAfterPost; override;
    procedure DoAfterScroll; override;
    procedure DoBeforeClose; override;
    procedure DoBeforeInsert; override;
    procedure DoBeforePost; override;
    procedure DoBeforeScroll; override;
    procedure DoFilterRecord(out Acceptable: Boolean); override;
    procedure DoOnNewRecord; override;
    procedure InternalClose; override;
    procedure InternalDelete; override;
    procedure InternalRefresh; override;
    procedure LoadBlobIntoBuffer(FieldDef: TFieldDef; ABlobBuf: PBufBlobField); override;
    procedure Loaded; override;
    procedure SetActive(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    { Troca os registros pelos de outra tabela ou consulta aberta, do jeito que ela está filtrada e
      ordenada. Sem campos próprios, copia também os campos; com eles, preenche os de mesmo nome.
      AAppend: junta aos registros que já existem. }
    procedure CopyFrom(ASource: TDataSet; AAppend: Boolean = False);
    // Apaga todos os registros, sem chamar os eventos de cada um
    procedure EmptyTable;
    procedure LoadFromFile(const AFileName: String);
    procedure SaveToFile(const AFileName: String);
  published
    property Active: Boolean read GetActive write ChooseActive default False;
    // Como em "valor > 10 and nome = 'Ana'". Vale com Filtered ligado.
    property FieldDefs stored StoreFieldDefs;
    property Filter: String read FFilterText write SetFilter;
    // Onde os registros ficam: lidos ao abrir, se o arquivo existir, e gravados ao fechar
    property FileName: String read FFileName write FFileName;
    // A ordem: nomes separados por ponto e vírgula, com DESC para o maior primeiro
    property IndexFieldNames: String read FOrder write SetOrder;
    // Os índices internos, que a ordem cria ao abrir: no formulário, atrapalhariam a abertura
    property IndexDefs stored False;
    property IndexName stored False;
    property MaxIndexesCount stored False;
  end;

implementation

uses
  dbf_common;

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele
{$WARN 5024 OFF}

type
  { TStore }

  // O arquivo passa por ela, e guarda só os registros que valem, sem os apagados
  TStore = class(TBufDataset)
  protected
    class function FieldDefsClass: TFieldDefsClass; override;
    procedure CreateFields; override;
    procedure DoAfterPost; override;
    procedure LoadBlobIntoBuffer(FieldDef: TFieldDef; ABlobBuf: PBufBlobField); override;
  end;

  { TFilterValue }

  // O valor de um campo do filtro, em um endereço que não muda
  TFilterValue = class
    Field: TField;
    Flag: Boolean;
    Large: Int64;
    Moment: TDateTimeRec;
    Number: Double;
    Whole: Integer;
    Text: String;
    Start: PChar;
    procedure Refresh;
  end;

const
  TextTypes = [ftString, ftFixedChar, ftWideString, ftFixedWideChar];
  SizedTypes = TextTypes + [ftBytes, ftVarBytes, ftBCD, ftFMTBcd, ftGuid];

procedure Refuse(const AMessage: String);
begin
  raise ECDDatabaseError.Create(ekOption, AMessage);
end;

// AddFieldDef cria o campo sem a página de código
function NewDef(ADefs: TFieldDefs): TFieldDef;
begin
  Result := TCollection(ADefs).Add as TFieldDef;
end;

// Os campos que o programa ou o leitor de arquivos criou contam bytes: refaz contando letras
procedure CountLetters(ADefs: TFieldDefs);
var
  I: Integer;
  Def: TFieldDef;
  Old: TFieldDefs;
  Wrong: Boolean;
begin
  Wrong := False;
  for I := 0 to ADefs.Count - 1 do
    // O número da coluna não acompanha quando uma do meio sai
    Wrong := Wrong or (ADefs[I].FieldNo <> I + 1)
      or ((ADefs[I].DataType in [ftString, ftFixedChar, ftMemo]) and (ADefs[I].Codepage <> CP_UTF8));
  if not Wrong then
    Exit;
  // De uma lista à parte: o número de cada campo vem da ordem em que ele é criado
  Old := TFieldDefs.Create(nil);
  ADefs.BeginUpdate;
  try
    Old.Assign(ADefs);
    ADefs.Clear;
    for I := 0 to Old.Count - 1 do
    begin
      Def := NewDef(ADefs);
      Def.Name := Old[I].Name;
      Def.DataType := Old[I].DataType;
      Def.Size := Old[I].Size;
      if Old[I].Precision > 0 then
        Def.Precision := Old[I].Precision;
      Def.Attributes := Old[I].Attributes;
      Def.InternalCalcField := Old[I].InternalCalcField;
      Def.Required := Old[I].Required;
    end;
  finally
    ADefs.EndUpdate;
    Old.Free;
  end;
end;

procedure CopyField(ASource, ATarget: TField);
var
  Stream: TMemoryStream;
begin
  if ASource.IsNull then
  begin
    ATarget.Clear;
    Exit;
  end;
  case ATarget.DataType of
    ftString, ftFixedChar, ftWideString, ftFixedWideChar, ftMemo, ftWideMemo:
      ATarget.AsUnicodeString := ASource.AsUnicodeString;
    ftSmallint, ftInteger, ftWord, ftAutoInc, ftLargeint: ATarget.AsLargeInt := ASource.AsLargeInt;
    ftFloat, ftCurrency: ATarget.AsFloat := ASource.AsFloat;
    ftBCD: ATarget.AsCurrency := ASource.AsCurrency;
    ftFMTBcd: ATarget.AsBCD := ASource.AsBCD;
    ftDate, ftTime, ftDateTime, ftTimeStamp: ATarget.AsDateTime := ASource.AsDateTime;
    ftBoolean: ATarget.AsBoolean := ASource.AsBoolean;
  else
    if (ATarget is TBlobField) and (ASource is TBlobField) then
    begin
      Stream := TMemoryStream.Create;
      try
        TBlobField(ASource).SaveToStream(Stream);
        Stream.Position := 0;
        TBlobField(ATarget).LoadFromStream(Stream);
      finally
        Stream.Free;
      end;
    end
    else
      ATarget.Value := ASource.Value;
  end;
end;

procedure CopyDefs(ASource: TDataSet; ATarget: TFieldDefs);
var
  Def: TFieldDef;
  Field: TField;
  I: Integer;
begin
  ATarget.BeginUpdate;
  try
    ATarget.Clear;
    for I := 0 to ASource.Fields.Count - 1 do
    begin
      Field := ASource.Fields[I];
      Def := NewDef(ATarget);
      Def.Name := Field.FieldName;
      Def.DataType := Field.DataType;
      Def.Size := 0;
      if Field.DataType in SizedTypes then
        Def.Size := Field.Size;
      if Field is TBCDField then
        Def.Precision := TBCDField(Field).Precision
      else if Field is TFMTBCDField then
        Def.Precision := TFMTBCDField(Field).Precision;
    end;
  finally
    ATarget.EndUpdate;
  end;
end;

// Percorre a origem sem mexer em quem a mostra. ATarget já está aberta.
procedure CopyRecords(ASource, ATarget: TDataSet);
var
  I: Integer;
  Place: TBookmark;
  Sources, Targets: array of TField;
begin
  Sources := nil;
  Targets := nil;
  for I := 0 to ATarget.Fields.Count - 1 do
    if (ATarget.Fields[I].FieldKind = fkData) and (ASource.FindField(ATarget.Fields[I].FieldName) <> nil) then
    begin
      SetLength(Sources, Length(Sources) + 1);
      SetLength(Targets, Length(Targets) + 1);
      Sources[High(Sources)] := ASource.FieldByName(ATarget.Fields[I].FieldName);
      Targets[High(Targets)] := ATarget.Fields[I];
    end;
  if Targets = nil then
    Refuse('Nenhum campo tem o mesmo nome nas duas tabelas');
  ASource.CheckBrowseMode;
  ASource.DisableControls;
  try
    Place := ASource.Bookmark;
    try
      ASource.First;
      while not ASource.EOF do
      begin
        ATarget.Append;
        try
          for I := 0 to High(Targets) do
            CopyField(Sources[I], Targets[I]);
          ATarget.Post;
        except
          ATarget.Cancel;
          raise;
        end;
        ASource.Next;
      end;
    finally
      if (Length(Place) > 0) and ASource.BookmarkValid(Place) then
        ASource.Bookmark := Place;
    end;
  finally
    ASource.EnableControls;
  end;
end;

{ TCDFieldDef }

constructor TCDFieldDef.Create(ACollection: TCollection);
var
  N: Integer;
  Owner: TPersistent;
begin
  // O FPC só guarda a página de código ao criar, e só para um texto
  inherited Create(TFieldDefs(ACollection), '', ftString, 0, False, ACollection.Count + 1, CP_UTF8);
  Precision := 0;
  Owner := (ACollection as TFieldDefs).DataSet;
  if (Owner is TCDMemTable) and ([csDesigning, csLoading] * TCDMemTable(Owner).ComponentState = [csDesigning])
    and not TCDMemTable(Owner).FSettingFields then
  begin
    // Um campo novo no Inspetor já nasce pronto
    Size := 50;
    N := ACollection.Count;
    while TFieldDefs(ACollection).IndexOf('Campo' + IntToStr(N)) >= 0 do
      Inc(N);
    Name := 'Campo' + IntToStr(N);
  end
  else
    DataType := ftUnknown;
end;

{ TCDFieldDefs }

class function TCDFieldDefs.FieldDefClass: TFieldDefClass;
begin
  Result := TCDFieldDef;
end;

procedure TCDFieldDefs.Update(AItem: TCollectionItem);
var
  Def: TFieldDef;
begin
  inherited Update(AItem);
  if not (DataSet is TCDMemTable) or (csLoading in DataSet.ComponentState) then
    Exit;
  // Trocar um texto por um número não pode deixar o tamanho do texto, que o número não aceita
  if AItem is TFieldDef then
  begin
    Def := TFieldDef(AItem);
    if (Def.Size <> 0) and not (Def.DataType in SizedTypes + [ftUnknown]) then
    begin
      Def.Size := 0;
      Exit;
    end;
  end;
  TCDMemTable(DataSet).FieldsChanged;
end;

{ TStore }

class function TStore.FieldDefsClass: TFieldDefsClass;
begin
  Result := TCDFieldDefs;
end;

procedure TStore.DoAfterPost;
begin
  MergeChangeLog;
end;

procedure TStore.CreateFields;
begin
  CountLetters(FieldDefs);
  inherited CreateFields;
end;

// Os blobs já estão todos na memória
procedure TStore.LoadBlobIntoBuffer(FieldDef: TFieldDef; ABlobBuf: PBufBlobField);
begin
end;

{ TFilterValue }

procedure TFilterValue.Refresh;
begin
  case Field.DataType of
    ftString, ftFixedChar, ftWideString, ftFixedWideChar, ftMemo, ftWideMemo:
    begin
      Text := Field.AsUTF8String;
      Start := PChar(Text);
    end;
    ftBoolean: Flag := Field.AsBoolean;
    ftSmallint, ftInteger, ftWord, ftAutoInc: Whole := Field.AsInteger;
    ftLargeint: Large := Field.AsLargeInt;
    ftDate, ftTime, ftDateTime, ftTimeStamp: Moment.DateTime := Field.AsDateTime;
  else
    Number := Field.AsFloat;
  end;
end;

{ TCDFilter }

constructor TCDFilter.Create(ADataSet: TDataSet; const AText: String);
begin
  FValues := TList.Create;
  inherited Create(ADataSet);
  CaseInsensitive := foCaseInsensitive in ADataSet.FilterOptions;
  PartialMatch := not (foNoPartialCompare in ADataSet.FilterOptions);
  // Entre parênteses, o nome de um campo sozinho também é uma expressão
  ParseExpression('(' + AText + ')');
  if ResultType <> etBoolean then
    Refuse('O filtro precisa comparar valores, como em valor > 10');
end;

destructor TCDFilter.Destroy;
var
  I: Integer;
begin
  inherited Destroy;
  for I := 0 to FValues.Count - 1 do
    TObject(FValues[I]).Free;
  FValues.Free;
end;

procedure TCDFilter.HandleUnknownVariable(VarName: String);
var
  Field: TField;
  Value: TFilterValue;
begin
  Field := GetVariableInfo(VarName);
  if Field = nil then
    Refuse('O filtro usa um campo que não existe: ' + VarName);
  Value := TFilterValue.Create;
  FValues.Add(Value);
  Value.Field := Field;
  Value.Start := PChar(Value.Text);
  case Field.DataType of
    ftString, ftFixedChar, ftWideString, ftFixedWideChar, ftMemo, ftWideMemo:
      DefineStringVariable(VarName, @Value.Start);
    ftBoolean: DefineBooleanVariable(VarName, @Value.Flag);
    ftSmallint, ftInteger, ftWord, ftAutoInc: DefineIntegerVariable(VarName, @Value.Whole);
    ftLargeint: DefineLargeIntVariable(VarName, @Value.Large);
    ftDate, ftTime, ftDateTime, ftTimeStamp: DefineDateTimeVariable(VarName, @Value.Moment);
    ftFloat, ftCurrency, ftBCD, ftFMTBcd: DefineFloatVariable(VarName, @Value.Number);
  else
    Refuse('O filtro não sabe comparar o campo ' + VarName);
  end;
end;

function TCDFilter.Accepts: Boolean;
var
  I: Integer;
begin
  for I := 0 to FValues.Count - 1 do
    TFilterValue(FValues[I]).Refresh;
  Result := Boolean(ExtractFromBuffer(nil)^);
end;

function ReadStore(const AFileName: String): TStore;
begin
  Result := TStore.Create(nil);
  try
    try
      Result.LoadFromFile(AFileName);
    except
      on E: Exception do
        Refuse('Não foi possível ler ' + AFileName + ': ' + E.Message);
    end;
  except
    Result.Free;
    raise;
  end;
end;

{ TCDMemTable }

constructor TCDMemTable.Create(AOwner: TComponent);
begin
  FDeleted := TFPList.Create;
  FFormFields := TStringList.Create;
  inherited Create(AOwner);
end;

destructor TCDMemTable.Destroy;
begin
  // Aqui um erro ao gravar o arquivo deixaria o objeto pela metade
  try
    if State <> dsInactive then
      Close;
  except
    if Assigned(ApplicationHandleException) then
      ApplicationHandleException(Self);
  end;
  FFileName := '';
  FreeAndNil(FPending);
  FreeAndNil(FFilter);
  FreeAndNil(FDeleted);
  FreeAndNil(FFormFields);
  inherited Destroy;
end;

class function TCDMemTable.FieldDefsClass: TFieldDefsClass;
begin
  Result := TCDFieldDefs;
end;

procedure TCDMemTable.CreateFields;
begin
  CountLetters(FieldDefs);
  inherited CreateFields;
end;

procedure TCDMemTable.LoadBlobIntoBuffer(FieldDef: TFieldDef; ABlobBuf: PBufBlobField);
begin
end;

procedure TCDMemTable.CheckFields;
var
  I: Integer;
begin
  CheckOrder(FOrder);
  if (FieldDefs.Count = 0) and (Fields.Count = 0) then
    Refuse(Name + ' não tem campos: crie-os com um duplo clique nela, ou use CopyFrom');
  for I := 0 to FieldDefs.Count - 1 do
  begin
    if FieldDefs[I].DataType = ftUnknown then
      Refuse('Escolha DataType do campo ' + FieldDefs[I].Name);
    if (FieldDefs[I].DataType in TextTypes) and (FieldDefs[I].Size <= 0) then
      Refuse('Diga em Size quantas letras cabem no campo ' + FieldDefs[I].Name);
    if (FieldDefs[I].DataType = ftFMTBcd) and (FieldDefs[I].Precision <= 0) then
      FieldDefs[I].Precision := 18;
  end;
end;

procedure TCDMemTable.SetActive(Value: Boolean);
begin
  if Value and (State = dsInactive) and not (csLoading in ComponentState) then
  begin
    FSettingFields := True;
    try
      FreeAndNil(FPending);
      TakeFormFields;
      // O designer mostra só os campos: o arquivo é do programa
      if (FFileName <> '') and not (csDesigning in ComponentState) and not FKeepFields
        and FileExists(FFileName) then
        FPending := ReadStore(FFileName);
      if (FPending <> nil) and (FieldDefs.Count = 0) and (Fields.Count = 0) then
      begin
        CopyDefs(FPending, FieldDefs);
        FCopied := True;
      end;
      CheckFields;
      if Fields.Count = 0 then
      begin
        FOwnFields := True;
        CreateFields;
      end;
      CountLetters(FieldDefs);
      BindFields(True);
      FNextID := 1;
    except
      if FOwnFields and not FKeepFields then
      begin
        FOwnFields := False;
        DestroyFields;
      end;
      FreeAndNil(FPending);
      FSettingFields := False;
      raise;
    end;
    FSettingFields := False;
  end;
  inherited SetActive(Value);
end;

procedure TCDMemTable.InternalClose;
var
  I: Integer;
begin
  // Ele guarda os campos, que podem ser outros ao abrir de novo
  FreeAndNil(FFilter);
  inherited InternalClose;
  for I := 0 to FDeleted.Count - 1 do
    FreeMem(FDeleted[I]);
  FDeleted.Clear;
  // O TBufDataset não abre com a ordem escolhida antes: ela entra depois de abrir
  inherited IndexFieldNames := '';
  if FOwnFields and not FKeepFields then
  begin
    FOwnFields := False;
    DestroyFields;
  end;
  if not FKeepFields then
    DropFormFields;
end;

// Não há de onde ler de novo, e o TBufDataset perderia os registros
procedure TCDMemTable.InternalRefresh;
begin
end;

procedure TCDMemTable.DoAfterOpen;
var
  Source: TBufDataset;
begin
  if FPending <> nil then
  begin
    Source := FPending;
    FPending := nil;
    try
      Append(Source);
      First;
    finally
      Source.Free;
    end;
  end;
  if FOrder <> '' then
  begin
    inherited IndexFieldNames := FOrder;
    First;
  end;
  if not FKeepFields then
    inherited DoAfterOpen;
end;

procedure TCDMemTable.DoBeforeClose;
begin
  if FKeepFields then
    Exit;
  inherited DoBeforeClose;
  if State in dsEditModes then
    Cancel;
  if (FFileName <> '') and not (csDesigning in ComponentState) then
    SaveToFile(FFileName);
end;

procedure TCDMemTable.DoBeforeInsert;
begin
  if not FCopying then
    inherited DoBeforeInsert;
end;

procedure TCDMemTable.DoFilterRecord(out Acceptable: Boolean);
begin
  inherited DoFilterRecord(Acceptable);
  if not Acceptable or (FFilterText = '') then
    Exit;
  if FFilter = nil then
    FFilter := TCDFilter.Create(Self, FFilterText);
  Acceptable := FFilter.Accepts;
end;

procedure TCDMemTable.SetFilter(const AValue: String);
var
  New: TCDFilter;
begin
  if AValue = FFilterText then
    Exit;
  New := nil;
  // Um filtro errado não pode tirar o que estava valendo
  if (State <> dsInactive) and (AValue <> '') then
    New := TCDFilter.Create(Self, AValue);
  FFilter.Free;
  FFilter := New;
  FFilterText := AValue;
  if (State <> dsInactive) and Filtered then
  begin
    CheckBrowseMode;
    First;
  end;
end;

procedure TCDMemTable.DoAfterInsert;
begin
  if not FCopying then
    inherited DoAfterInsert;
end;

procedure TCDMemTable.DoAfterPost;
begin
  MergeChangeLog;
  if not FCopying then
    inherited DoAfterPost;
end;

{ O histórico para ApplyUpdates não serve aqui, e o TBufDataset o percorre inteiro a cada registro.
  Ao esquecê-lo, ele perde a memória dos apagados: ela fica em FDeleted e é devolvida ao fechar,
  porque um marcador de uma grade ainda pode apontar para lá. }
procedure TCDMemTable.InternalDelete;
var
  Place: TBookmark;
begin
  Place := Bookmark;
  inherited InternalDelete;
  if Length(Place) >= SizeOf(TBufBookmark) then
    FDeleted.Add(PBufBookmark(@Place[0])^.BookmarkData);
  MergeChangeLog;
end;

procedure TCDMemTable.DoBeforeScroll;
begin
  if not FCopying then
    inherited DoBeforeScroll;
end;

procedure TCDMemTable.DoAfterScroll;
begin
  if not FCopying then
    inherited DoAfterScroll;
end;

procedure TCDMemTable.DoOnNewRecord;
var
  I: Integer;
begin
  for I := 0 to Fields.Count - 1 do
    if Fields[I].DataType = ftAutoInc then
      Fields[I].AsInteger := FNextID;
  if not FCopying then
    inherited DoOnNewRecord;
end;

procedure TCDMemTable.DoBeforePost;
var
  I: Integer;
begin
  if not FCopying then
    inherited DoBeforePost;
  for I := 0 to Fields.Count - 1 do
    if (Fields[I].DataType = ftAutoInc) and (Fields[I].AsInteger >= FNextID) then
      FNextID := Fields[I].AsInteger + 1;
end;

{ Os registros entram sem os eventos, que são de quem digita }
procedure TCDMemTable.Append(ASource: TDataSet);
var
  WasFiltered: Boolean;
begin
  CheckBrowseMode;
  DisableControls;
  WasFiltered := Filtered;
  FCopying := True;
  try
    Filtered := False;
    CopyRecords(ASource, Self);
  finally
    Filtered := WasFiltered;
    FCopying := False;
    EnableControls;
  end;
end;

// Tem uma coluna na tabela: não é calculado a cada leitura nem vem de outra tabela
function HasColumn(AField: TField): Boolean;
begin
  Result := not (AField.FieldKind in [fkCalculated, fkLookup]);
end;

{ Cada campo do formulário é uma coluna, junto com as que só estão em FieldDefs. Vale o que está
  no campo, e a definição dele só existe com a tabela aberta. }
procedure TCDMemTable.TakeFormFields;
var
  At, I: Integer;
  Def: TFieldDef;
  Field: TField;
begin
  if FOwnFields then
    Exit;
  for I := 0 to Fields.Count - 1 do
  begin
    Field := Fields[I];
    if Field.FieldName = '' then
      Refuse('Escolha FieldName do campo ' + Field.Name);
    if Fields.FindField(Field.FieldName) <> Field then
      Refuse('Há dois campos com o nome ' + Field.FieldName);
    At := FieldDefs.IndexOf(Field.FieldName);
    if not HasColumn(Field) then
    begin
      if At >= 0 then
        FieldDefs.Delete(At);
      Continue;
    end;
    if At < 0 then
      Def := NewDef(FieldDefs)
    else
      Def := FieldDefs[At];
    Def.Name := Field.FieldName;
    Def.DataType := Field.DataType;
    Def.Size := 0;
    if Field.DataType in SizedTypes then
      Def.Size := Field.Size;
    if Field is TBCDField then
      Def.Precision := TBCDField(Field).Precision
    else if Field is TFMTBCDField then
      Def.Precision := TFMTBCDField(Field).Precision;
    Def.Required := Field.Required;
    Def.InternalCalcField := Field.FieldKind = fkInternalCalc;
    if FFormFields.IndexOf(Field.FieldName) < 0 then
      FFormFields.Add(Field.FieldName);
  end;
end;

// Assim um campo apagado ou com outro nome não deixa a coluna antiga
procedure TCDMemTable.DropFormFields;
var
  At, I: Integer;
  Setting: Boolean;
begin
  Setting := FSettingFields;
  FSettingFields := True;
  try
    for I := 0 to FFormFields.Count - 1 do
    begin
      At := FieldDefs.IndexOf(FFormFields[I]);
      if At >= 0 then
        FieldDefs.Delete(At);
    end;
    FFormFields.Clear;
  finally
    FSettingFields := Setting;
  end;
end;

// O que já está nos campos do formulário não precisa ir para ele de novo
function TCDMemTable.StoreFieldDefs: Boolean;
var
  I: Integer;
begin
  for I := 0 to FieldDefs.Count - 1 do
    if FFormFields.IndexOf(FieldDefs[I].Name) < 0 then
      Exit(True);
  Result := False;
end;

procedure TCDMemTable.TakeFields(ASource: TDataSet);
begin
  FSettingFields := True;
  try
    CopyDefs(ASource, FieldDefs);
  finally
    FSettingFields := False;
  end;
  FCopied := True;
end;

procedure TCDMemTable.CopyFrom(ASource: TDataSet; AAppend: Boolean);
begin
  if (ASource = nil) or (ASource = Self) or not ASource.Active then
    Refuse('CopyFrom precisa de outra tabela ou consulta, já aberta');
  DisableControls;
  try
    if not AAppend and (FCopied or ((FieldDefs.Count = 0) and (Fields.Count = 0))) then
    begin
      // Os campos são os da origem. Fechar não pode gravar no arquivo o que vai ser trocado.
      if State in dsEditModes then
        Cancel;
      FCopying := True;
      try
        if State <> dsInactive then
        begin
          FKeepFields := True;
          try
            inherited SetActive(False);
          finally
            FKeepFields := False;
          end;
          if FOwnFields then
          begin
            FOwnFields := False;
            DestroyFields;
          end;
        end;
      finally
        FCopying := False;
      end;
      TakeFields(ASource);
      EmptyTable;
    end
    else if not AAppend then
      EmptyTable
    else if State = dsInactive then
    begin
      if (FieldDefs.Count = 0) and (Fields.Count = 0) then
        TakeFields(ASource);
      Open;
    end;
    Append(ASource);
    First;
  finally
    EnableControls;
  end;
end;

procedure TCDMemTable.EmptyTable;
begin
  DisableControls;
  try
    if State in dsEditModes then
      Cancel;
    // Os campos continuam os mesmos, para quem guardou um deles em uma variável
    FKeepFields := True;
    try
      if State <> dsInactive then
        inherited SetActive(False);
      SetActive(True);
    finally
      FKeepFields := False;
    end;
  finally
    EnableControls;
  end;
end;

procedure TCDMemTable.LoadFromFile(const AFileName: String);
var
  Source: TStore;
begin
  Source := ReadStore(AFileName);
  try
    CopyFrom(Source);
  finally
    Source.Free;
  end;
end;

procedure TCDMemTable.SaveToFile(const AFileName: String);
var
  Provisional: String;
  Store: TStore;
  WasFiltered: Boolean;
begin
  if State = dsInactive then
    Refuse('Abra ' + Name + ' antes de gravar em arquivo');
  CheckBrowseMode;
  Store := TStore.Create(nil);
  try
    CopyDefs(Self, Store.FieldDefs);
    Store.CreateDataset;
    // O que um filtro esconde também é gravado
    DisableControls;
    WasFiltered := Filtered;
    FCopying := True;
    try
      Filtered := False;
      CopyRecords(Self, Store);
    finally
      Filtered := WasFiltered;
      FCopying := False;
      EnableControls;
    end;
    // Se faltar disco ou luz no meio, o arquivo de antes continua inteiro
    Provisional := AFileName + '.tmp';
    Store.SaveToFile(Provisional, dfBinary);
    if (FileExists(AFileName) and not SysUtils.DeleteFile(AFileName))
      or not RenameFile(Provisional, AFileName) then
      Refuse('Não foi possível gravar ' + AFileName);
  finally
    Store.Free;
  end;
end;

{ O FPC 3.2.2 põe todos os campos do maior para o menor se um deles for assim }
procedure TCDMemTable.CheckOrder(const AOrder: String);
{$IF FPC_FULLVERSION < 30204}
var
  Falling, Total: Integer;
  Item: String;
begin
  Falling := 0;
  Total := 0;
  for Item in AOrder.Split([';']) do
  begin
    Inc(Total);
    if Item.EndsWith(' DESC') then
      Inc(Falling);
  end;
  if (Falling > 0) and (Falling < Total) then
    Refuse('No Free Pascal ' + {$I %FPCVERSION%} + ', IndexFieldNames não mistura campos com e sem DESC. '
      + 'Use a mesma direção em todos, ou o Free Pascal 3.2.4');
end;
{$ELSE}
begin
end;
{$ENDIF}

procedure TCDMemTable.SetOrder(const AValue: String);
var
  Item, Text: String;
begin
  // O TBufDataset só entende " DESC" em maiúsculas e não ignora espaços
  Text := '';
  for Item in AValue.Split([';']) do
  begin
    if Trim(Item) = '' then
      Continue;
    if Text <> '' then
      Text := Text + ';';
    if SameText(Copy(Trim(Item), Length(Trim(Item)) - 4, 5), ' desc') then
      Text := Text + Trim(Copy(Trim(Item), 1, Length(Trim(Item)) - 5)) + ' DESC'
    else
      Text := Text + Trim(Item);
  end;
  // Ao carregar o formulário, quem avisa é a abertura
  if not (csLoading in ComponentState) then
    CheckOrder(Text);
  FOrder := Text;
  if State = dsInactive then
    Exit;
  inherited IndexFieldNames := Text;
  if (Text = '') and (State = dsBrowse) then
    Resync([]);
end;

function TCDMemTable.GetActive: Boolean;
begin
  if csDesigning in ComponentState then
    Result := FWantActive
  else
    Result := inherited Active;
end;

procedure TCDMemTable.ChooseActive(AValue: Boolean);
begin
  if not (csDesigning in ComponentState) then
  begin
    SetActive(AValue);
    Exit;
  end;
  if not (csLoading in ComponentState) then
    SetActive(AValue);
  FWantActive := AValue;
end;

procedure TCDMemTable.Loaded;
var
  I: Integer;
begin
  inherited Loaded;
  // As que foram para o arquivo com a tabela aberta
  for I := 0 to Fields.Count - 1 do
    if HasColumn(Fields[I]) and (FieldDefs.IndexOf(Fields[I].FieldName) >= 0)
      and (FFormFields.IndexOf(Fields[I].FieldName) < 0) then
      FFormFields.Add(Fields[I].FieldName);
  if State = dsInactive then
    DropFormFields;
  if csDesigning in ComponentState then
    Preview;
end;

procedure TCDMemTable.FieldsChanged;
begin
  if FSettingFields then
    Exit;
  FCopied := False;
  if [csDesigning, csLoading, csDestroying] * ComponentState = [csDesigning] then
    Preview;
end;

{ No designer, a tabela aberta mostra as colunas na grade enquanto os campos mudam }
procedure TCDMemTable.Preview;
begin
  if State <> dsInactive then
    SetActive(False);
  if not FWantActive then
    Exit;
  try
    SetActive(True);
  except
    // Um campo pela metade: ela abre quando ele estiver pronto
    on EDatabaseError do;
  end;
end;

end.
