unit CraftDAC.MemTable;

{$mode objfpc}{$H+}

{ TCDMemTable: uma tabela na memória, sem banco.

  Os campos são os de FieldDefs, ou os de quem foi copiado com CopyFrom. Fechar a tabela esvazia, a
  menos que FileName diga onde guardar os registros.

  Ela anota o que muda: ApplyUpdates grava no banco só isso, e CancelUpdates desfaz. Fechar esquece
  as mudanças, e o arquivo de FileName não as guarda. }

interface

uses
  Classes, SysUtils, DB, BufDataset, bufdataset_parser, dbf_prsdef, contnrs, CraftDAC.Driver,
  CraftDAC.Changes;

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
    FBefore: TCDValues;         // o registro antes da edição que começou
    FChangeCount: Integer;
    FChangeOf: TFPHashList;     // a mudança de cada registro, pelo endereço dele
    FChanges: TFPObjectList;
    FColumns: array of TField;  // os campos que uma mudança guarda
    FGivenID: Integer;
    FSettled: Boolean;          // o que muda agora não é para gravar no banco
    procedure Append(ASource: TDataSet; ASettled: Boolean);
    function ChangeOf(const APlace: TBookmark): TCDChange;
    procedure ForgetChanges;
    function Note(AKind: TUpdateKind; const APlace: TBookmark): TCDChange;
    function PlaceOf: TBookmark;
    function ReadValues: TCDValues;
    procedure Rewrite(AChanges: TCDChanges);
    procedure WriteValues(const AValues: TCDValues);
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
    procedure DoAfterDelete; override;
    procedure DoAfterEdit; override;
    procedure DoAfterInsert; override;
    procedure DoAfterOpen; override;
    procedure DoAfterPost; override;
    procedure DoAfterScroll; override;
    procedure DoBeforeClose; override;
    procedure DoBeforeDelete; override;
    procedure DoBeforeEdit; override;
    procedure DoBeforeInsert; override;
    procedure DoBeforePost; override;
    procedure DoBeforeScroll; override;
    procedure DoFilterRecord(out Acceptable: Boolean); override;
    procedure DoOnNewRecord; override;
    procedure InternalClose; override;
    function GetChangeCount: Integer; override;
    procedure InternalDelete; override;
    procedure InternalEdit; override;
    procedure InternalPost; override;
    procedure InternalRefresh; override;
    procedure LoadBlobIntoBuffer(FieldDef: TFieldDef; ABlobBuf: PBufBlobField); override;
    procedure Loaded; override;
    procedure SetActive(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    { Troca os registros pelos de outra tabela ou consulta aberta, do jeito que ela está filtrada e
      ordenada. Sem campos próprios, copia também os campos; com eles, preenche os de mesmo nome.
      AAppend: junta aos registros que já existem.
      Os registros copiados são os que já estão no banco; com AAppend, são novos para ApplyUpdates. }
    procedure CopyFrom(ASource: TDataSet; AAppend: Boolean = False);
    { Grava no banco só o que foi incluído, alterado e apagado, na tabela de um TCDQuery ou TCDTable.
      É tudo ou nada: com um erro, as mudanças continuam aqui, com o registro do erro selecionado.
      Quem mudou o mesmo registro no banco é avisado como no TCDQuery, com OnConflict. Depois,
      cada registro fica como o banco o gravou, com o número que ele deu. }
    procedure ApplyUpdates(ATarget: TDataSet); reintroduce;
    // Volta ao que era no último CopyFrom ou ApplyUpdates. Um registro apagado volta no fim
    procedure CancelUpdates; override;
    // O que ApplyUpdates faria com o registro atual: usInserted, usModified ou usUnmodified
    function UpdateStatus: TUpdateStatus; override;
    // Apaga todos os registros, sem chamar os eventos de cada um, e esquece as mudanças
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
  FChanges := TFPObjectList.Create(True);
  FChangeOf := TFPHashList.Create;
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
  FreeAndNil(FChanges);
  FreeAndNil(FChangeOf);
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
  ForgetChanges;
  FColumns := nil;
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
    // O que veio do arquivo não é uma mudança
    Source := FPending;
    FPending := nil;
    try
      Append(Source, True);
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
  Before: TCDValues;
  Change: TCDChange;
  Place: TBookmark;
begin
  Place := Bookmark;
  Before := nil;
  if not FSettled and (ChangeOf(Place) = nil) then
    Before := ReadValues;
  inherited InternalDelete;
  if not FSettled then
  begin
    Change := Note(ukDelete, Place);
    if Before <> nil then
      Change.Before := Before;
  end;
  if Length(Place) >= SizeOf(TBufBookmark) then
    FDeleted.Add(PBufBookmark(@Place[0])^.BookmarkData);
  MergeChangeLog;
end;

procedure TCDMemTable.InternalEdit;
begin
  if not FSettled then
    FBefore := ReadValues;
  inherited InternalEdit;
end;

procedure TCDMemTable.InternalPost;
var
  Change: TCDChange;
  Inserting: Boolean;
  Place: TBookmark;
begin
  Inserting := State = dsInsert;
  inherited InternalPost;
  if FSettled then
    Exit;
  // Depois daqui, um filtro pode já ter escondido o registro
  Place := PlaceOf;
  if Inserting then
  begin
    Change := Note(ukInsert, Place);
    if not FCopying then
      Change.GivenID := FGivenID;
  end
  else if ChangeOf(Place) = nil then
    Note(ukModify, Place).Before := FBefore;
  FBefore := nil;
end;

procedure TCDMemTable.DoBeforeEdit;
begin
  if not FCopying then
    inherited DoBeforeEdit;
end;

procedure TCDMemTable.DoAfterEdit;
begin
  if not FCopying then
    inherited DoAfterEdit;
end;

procedure TCDMemTable.DoBeforeDelete;
begin
  if not FCopying then
    inherited DoBeforeDelete;
end;

procedure TCDMemTable.DoAfterDelete;
begin
  if not FCopying then
    inherited DoAfterDelete;
end;

{ As mudanças }

// Um apagado só devolve a memória ao fechar: o endereço dele não vira o de outro registro
function RecordKey(const APlace: TBookmark): ShortString;
begin
  Result := '';
  SetLength(Result, SizeOf(Pointer));
  Move(PBufBookmark(@APlace[0])^.BookmarkData, Result[1], SizeOf(Pointer));
end;

function TCDMemTable.PlaceOf: TBookmark;
begin
  Result := nil;
  SetLength(Result, BookmarkSize);
  GetBookmarkData(ActiveBuffer, @Result[0]);
end;

function TCDMemTable.ChangeOf(const APlace: TBookmark): TCDChange;
begin
  Result := nil;
  if Length(APlace) >= SizeOf(TBufBookmark) then
    Result := TCDChange(FChangeOf.Find(RecordKey(APlace)));
end;

function TCDMemTable.Note(AKind: TUpdateKind; const APlace: TBookmark): TCDChange;
begin
  Result := ChangeOf(APlace);
  if Result = nil then
  begin
    Result := TCDChange.Create;
    Result.Kind := AKind;
    Result.Place := APlace;
    FChanges.Add(Result);
    FChangeOf.Add(RecordKey(APlace), Result);
    Inc(FChangeCount);
  end
  else if AKind = ukDelete then
    if Result.Kind = ukInsert then
    begin
      Result.Dropped := True;
      Dec(FChangeCount);
    end
    else
      Result.Kind := ukDelete;
end;

procedure TCDMemTable.ForgetChanges;
begin
  FChangeOf.Clear;
  FChanges.Clear;
  FChangeCount := 0;
  FBefore := nil;
end;

function TCDMemTable.GetChangeCount: Integer;
begin
  Result := FChangeCount;
end;

function TCDMemTable.UpdateStatus: TUpdateStatus;
var
  Change: TCDChange;
begin
  Result := usUnmodified;
  if (State = dsInactive) or IsEmpty then
    Exit;
  Change := ChangeOf(PlaceOf);
  if Change <> nil then
    if Change.Kind = ukInsert then
      Result := usInserted
    else
      Result := usModified;
end;

function TCDMemTable.ReadValues: TCDValues;
var
  I: Integer;
begin
  if FColumns = nil then
    for I := 0 to Fields.Count - 1 do
      if Fields[I].FieldKind = fkData then
      begin
        SetLength(FColumns, Length(FColumns) + 1);
        FColumns[High(FColumns)] := Fields[I];
      end;
  Result := nil;
  SetLength(Result, Length(FColumns));
  for I := 0 to High(FColumns) do
    Result[I] := CDReadValue(FColumns[I]);
end;

type
  TFieldRules = record
    ReadOnly, Required: Boolean;
    OnChange: TFieldNotifyEvent;
    OnValidate: TFieldNotifyEvent;
  end;

{ Os valores vêm do banco ou de antes: as regras e os eventos, que são para quem digita, esperam }
procedure TCDMemTable.WriteValues(const AValues: TCDValues);
var
  I: Integer;
  Rules: array of TFieldRules;
begin
  Rules := nil;
  SetLength(Rules, Length(FColumns));
  for I := 0 to High(FColumns) do
  begin
    Rules[I].ReadOnly := FColumns[I].ReadOnly;
    Rules[I].Required := FColumns[I].Required;
    Rules[I].OnChange := FColumns[I].OnChange;
    Rules[I].OnValidate := FColumns[I].OnValidate;
    FColumns[I].ReadOnly := False;
    FColumns[I].Required := False;
    FColumns[I].OnChange := nil;
    FColumns[I].OnValidate := nil;
  end;
  try
    try
      for I := 0 to High(FColumns) do
        CDWriteValue(FColumns[I], AValues[I]);
      Post;
    except
      Cancel;
      raise;
    end;
  finally
    for I := 0 to High(FColumns) do
    begin
      FColumns[I].ReadOnly := Rules[I].ReadOnly;
      FColumns[I].Required := Rules[I].Required;
      FColumns[I].OnChange := Rules[I].OnChange;
      FColumns[I].OnValidate := Rules[I].OnValidate;
    end;
  end;
end;

procedure TCDMemTable.CancelUpdates;
var
  Change: TCDChange;
  I: Integer;
  Place: TBookmark;
  WasFiltered: Boolean;
begin
  if State in dsEditModes then
    Cancel;
  if (State = dsInactive) or (FChanges.Count = 0) then
    Exit;
  DisableControls;
  Place := Bookmark;
  WasFiltered := Filtered;
  FCopying := True;
  FSettled := True;
  try
    Filtered := False;
    for I := FChanges.Count - 1 downto 0 do
    begin
      Change := TCDChange(FChanges[I]);
      if Change.Dropped then
        Continue;
      if Change.Kind = ukDelete then
        inherited Append
      else
        GotoBookmark(Change.Place);
      case Change.Kind of
        ukInsert:
        begin
          Delete;
          Continue;
        end;
        ukModify: Edit;
      end;
      WriteValues(Change.Before);
    end;
    ForgetChanges;
  finally
    Filtered := WasFiltered;
    if (Length(Place) > 0) and BookmarkValid(Place) then
      GotoBookmark(Place)
    else
      First;
    FSettled := False;
    FCopying := False;
    EnableControls;
  end;
end;

// O que o banco gravou pode ser diferente: o número do registro, uma data que ele preenche
procedure TCDMemTable.Rewrite(AChanges: TCDChanges);
var
  Change: TCDChange;
  Differs: Boolean;
  I: Integer;
  Now: TCDValues;
begin
  for Change in AChanges.Items do
  begin
    if Change.Kind = ukDelete then
      Continue;
    GotoBookmark(Change.Place);
    Now := ReadValues;
    Differs := False;
    for I := 0 to High(Now) do
      Differs := Differs or not CDSameValue(Now[I], Change.After[I]);
    if not Differs then
      Continue;
    Edit;
    WriteValues(Change.After);
  end;
end;

procedure TCDMemTable.ApplyUpdates(ATarget: TDataSet);
const
  Order: array[0..2] of TUpdateKind = (ukDelete, ukModify, ukInsert);
var
  Change: TCDChange;
  Changes: TCDChanges;
  I: Integer;
  Kind: TUpdateKind;
  Place: TBookmark;
  Target: ICDChangeTarget;
  WasFiltered: Boolean;

  function Changed: Boolean;
  var
    N: Integer;
  begin
    Result := Change.Kind <> ukModify;
    for N := 0 to High(Change.Before) do
      Result := Result or not CDSameValue(Change.Before[N], Change.After[N]);
  end;

begin
  if not Supports(ATarget, ICDChangeTarget, Target) then
    Refuse('ApplyUpdates grava com um TCDQuery ou um TCDTable: ApplyUpdates(CDQuery1)');
  if State = dsInactive then
    Refuse('Abra ' + Name + ' antes de gravar as mudanças');
  CheckBrowseMode;
  if FChangeCount = 0 then
    Exit;
  Changes := TCDChanges.Create;
  DisableControls;
  Place := Bookmark;
  WasFiltered := Filtered;
  FCopying := True;
  FSettled := True;
  try
    Filtered := False;
    ReadValues;
    SetLength(Changes.Names, Length(FColumns));
    for I := 0 to High(FColumns) do
      Changes.Names[I] := FColumns[I].FieldName;
    for Kind in Order do
      for I := 0 to FChanges.Count - 1 do
      begin
        Change := TCDChange(FChanges[I]);
        if Change.Dropped or (Change.Kind <> Kind) then
          Continue;
        if Kind <> ukDelete then
        begin
          GotoBookmark(Change.Place);
          Change.After := ReadValues;
          if not Changed then
            Continue;
        end;
        SetLength(Changes.Items, Length(Changes.Items) + 1);
        Changes.Items[High(Changes.Items)] := Change;
      end;
    try
      if Changes.Items <> nil then
        Target.SaveChanges(Changes);
    except
      if (Changes.Failed <> nil) and (Changes.Failed.Kind <> ukDelete) then
        Place := Changes.Failed.Place;
      raise;
    end;
    // Daqui em diante já está no banco
    try
      Rewrite(Changes);
    finally
      ForgetChanges;
    end;
  finally
    Filtered := WasFiltered;
    if (Length(Place) > 0) and BookmarkValid(Place) then
      GotoBookmark(Place);
    FSettled := False;
    FCopying := False;
    Changes.Free;
    EnableControls;
  end;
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
  WasReadOnly: Boolean;
begin
  FGivenID := 0;
  for I := 0 to Fields.Count - 1 do
    if Fields[I].DataType = ftAutoInc then
    begin
      // Só leitura é para quem digita
      WasReadOnly := Fields[I].ReadOnly;
      Fields[I].ReadOnly := False;
      Fields[I].AsInteger := FNextID;
      Fields[I].ReadOnly := WasReadOnly;
      FGivenID := FNextID;
    end;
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
procedure TCDMemTable.Append(ASource: TDataSet; ASettled: Boolean);
var
  WasFiltered: Boolean;
begin
  CheckBrowseMode;
  DisableControls;
  WasFiltered := Filtered;
  FCopying := True;
  FSettled := ASettled;
  try
    Filtered := False;
    CopyRecords(ASource, Self);
  finally
    Filtered := WasFiltered;
    FCopying := False;
    FSettled := False;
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
    Append(ASource, not AAppend);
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
