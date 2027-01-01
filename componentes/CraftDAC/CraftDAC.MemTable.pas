unit CraftDAC.MemTable;

{$mode objfpc}{$H+}

{ TCDMemTable: uma tabela na memória, sem banco.

  Os campos são os de FieldDefs, ou os de quem foi copiado com CopyFrom. Fechar a tabela esvazia, a
  menos que FileName diga onde guardar os registros.

  Ela anota o que muda: ApplyUpdates grava no banco só isso, e CancelUpdates desfaz. Fechar esquece
  as mudanças, e o arquivo de FileName não as guarda. }

interface

uses
  Classes, SysUtils, Variants, DB, BufDataset, bufdataset_parser, dbf_prsdef, contnrs, CraftDAC.Driver,
  CraftDAC.Changes;

type
  { TCDFieldDef }

  /// <summary>A definição de um campo do TCDMemTable. O texto é sempre UTF-8, e Size conta letras
  /// em vez de bytes.</summary>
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

  /// <summary>Uma tabela na memória, sem banco. Fechar esvazia, a menos que FileName diga onde
  /// guardar os registros. Ela anota o que muda: ApplyUpdates grava no banco só isso, e
  /// CancelUpdates desfaz.</summary>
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
    FDetailFields, FMasterFields: String;
    FDetails: TFPList;          // as ligadas a esta
    FLink: TMasterDataLink;
    FLinked: array of TField;   // os campos daqui que combinam com os da principal
    FMaster: TCDMemTable;
    FMasterSource: TDataSource;
    FMasterValues: TCDValues;   // o que liga ao registro atual da principal
    FShowAll, FWantFiltered: Boolean;
    FTemporaryID: Integer;
    FUpdateQuery: TDataSet;
    FSettled: Boolean;          // o que muda agora não é para gravar no banco
    procedure Append(ASource: TDataSet; ASettled: Boolean);
    procedure ApplyFilter;
    function BelongsTo(const AValues: TCDValues): Boolean;
    procedure CheckLink;
    procedure DeleteLinked(const AValues: TCDValues);
    function GetMasterSource: TDataSource;
    function IsLinked: Boolean;
    procedure LinkChanged;
    procedure MasterChanged;
    function ReadMaster: TCDValues;
    procedure SetDetailFields(const AValue: String);
    procedure SetMaster(AValue: TCDMemTable);
    procedure SetMasterFields(const AValue: String);
    procedure SetMasterSource(AValue: TDataSource);
    procedure SetUpdateQuery(AValue: TDataSet);
    procedure ShowAll(AValue: Boolean);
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
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
    procedure SetActive(Value: Boolean); override;
    procedure SetFiltered(Value: Boolean); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    /// <summary>Troca os registros pelos de outra tabela ou consulta aberta, do jeito que ela está
    /// filtrada e ordenada. Sem campos próprios, copia também os campos; com eles, preenche os de
    /// mesmo nome.</summary>
    /// <param name="ASource">de onde copiar</param>
    /// <param name="AAppend">junta aos registros que já existem, e eles contam como novos para
    /// ApplyUpdates; sem ele, contam como já gravados no banco</param>
    procedure CopyFrom(ASource: TDataSet; AAppend: Boolean = False);
    /// <summary>Grava no banco só o que foi incluído, alterado e apagado. É tudo ou nada: com um
    /// erro, as mudanças continuam aqui, com o registro do erro selecionado. As tabelas ligadas a
    /// esta por MasterSource vão junto, cada uma pela sua UpdateQuery, e os itens recebem o número
    /// que o banco deu ao pedido novo. Quem mudou o mesmo registro no banco é avisado por
    /// OnConflict, do TCDQuery. Depois, cada registro fica como o banco o gravou.</summary>
    /// <param name="ATarget">o TCDQuery ou TCDTable da tabela do banco; sem ele, vale o de
    /// UpdateQuery</param>
    procedure ApplyUpdates(ATarget: TDataSet = nil); reintroduce;
    /// <summary>Desfaz as mudanças desde o último CopyFrom ou ApplyUpdates, também nas tabelas
    /// ligadas a esta. Um registro apagado volta no fim.</summary>
    procedure CancelUpdates; override;
    /// <summary>O que ApplyUpdates faria com o registro atual: usInserted, usModified ou
    /// usUnmodified.</summary>
    function UpdateStatus: TUpdateStatus; override;
    /// <summary>Apaga todos os registros, sem chamar os eventos de cada um, e esquece as mudanças.
    /// A tabela fica aberta.</summary>
    procedure EmptyTable;
    /// <summary>Troca os registros pelos de um arquivo gravado com SaveToFile, como no
    /// CopyFrom.</summary>
    procedure LoadFromFile(const AFileName: String);
    /// <summary>Grava os registros em um arquivo, também os que o filtro esconde. A tabela precisa
    /// estar aberta. Se algo falhar no meio da gravação, o arquivo de antes continua
    /// inteiro.</summary>
    procedure SaveToFile(const AFileName: String);
  published
    /// <summary>Se a tabela está aberta. Fechar esvazia, a menos que FileName esteja
    /// preenchido.</summary>
    property Active: Boolean read GetActive write ChooseActive default False;
    /// <summary>Os campos da tabela. No designer, use a janela de campos.</summary>
    property FieldDefs stored StoreFieldDefs;
    /// <summary>Quais registros aparecem, como em valor &gt; 10 and nome = 'Ana'. Vale com Filtered
    /// ligado.</summary>
    property Filter: String read FFilterText write SetFilter;
    /// <summary>Liga o filtro escrito em Filter.</summary>
    property Filtered: Boolean read FWantFiltered write SetFiltered default False;
    /// <summary>A tabela principal, para mostrar só os registros dela, como os itens de um pedido.
    /// Um registro novo já nasce ligado, e apagar o da principal apaga os daqui.</summary>
    property MasterSource: TDataSource read GetMasterSource write SetMasterSource;
    /// <summary>Os campos da tabela principal que fazem a ligação, como id. Mais de um se separa
    /// com ponto e vírgula.</summary>
    property MasterFields: String read FMasterFields write SetMasterFields;
    /// <summary>Os campos daqui que combinam com os de MasterFields, na mesma ordem, como
    /// pedido_id.</summary>
    property DetailFields: String read FDetailFields write SetDetailFields;
    /// <summary>O TCDQuery ou TCDTable que ApplyUpdates usa para gravar no banco.</summary>
    property UpdateQuery: TDataSet read FUpdateQuery write SetUpdateQuery;
    /// <summary>Onde os registros ficam guardados: lidos ao abrir, se o arquivo existir, e gravados
    /// ao fechar.</summary>
    property FileName: String read FFileName write FFileName;
    /// <summary>A ordem dos registros: nomes de campos separados por ponto e vírgula, com DESC para
    /// o maior primeiro, como em nome;valor DESC.</summary>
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
  { TCDMasterLink }

  // Avisa quando a principal muda de registro, abre ou fecha
  TCDMasterLink = class(TMasterDataLink)
  private
    FTable: TCDMemTable;
  protected
    procedure ActiveChanged; override;
    procedure DoMasterChange; override;
    procedure DoMasterDisable; override;
  end;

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
  FDetails := TFPList.Create;
  FFormFields := TStringList.Create;
  inherited Create(AOwner);
  FLink := TCDMasterLink.Create(Self);
  TCDMasterLink(FLink).FTable := Self;
end;

destructor TCDMemTable.Destroy;
begin
  // As ligadas a esta ficam sem principal
  while FDetails.Count > 0 do
    TCDMemTable(FDetails[0]).SetMaster(nil);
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
  SetMaster(nil);
  FreeAndNil(FLink);
  FreeAndNil(FDetails);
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
  FLinked := nil;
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
  if IsLinked then
  begin
    LinkChanged;
    First;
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
var
  I: Integer;
begin
  if FCopying then
    Exit;
  inherited DoBeforeInsert;
  if not IsLinked then
    Exit;
  // Um item precisa de um pedido que já existe
  if FLink.Active and (FLink.DataSet.State = dsInsert) then
    FLink.DataSet.Post;
  FMasterValues := ReadMaster;
  if FMasterValues = nil then
    Refuse('Inclua primeiro um registro na tabela principal de ' + Name);
  for I := 0 to High(FMasterValues) do
    if FMasterValues[I].IsNull then
      Refuse('Preencha primeiro o campo ' + TField(FLink.Fields[I]).FieldName + ' na tabela principal de ' + Name);
end;

procedure TCDMemTable.DoFilterRecord(out Acceptable: Boolean);
begin
  Acceptable := not IsLinked or BelongsTo(FMasterValues);
  if not Acceptable or not FWantFiltered then
    Exit;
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
var
  Detail: TCDMemTable;
  I, N: Integer;
  Values: TCDValues;
begin
  if not FCopying then
    inherited DoBeforeDelete;
  if FSettled then
    Exit;
  for I := 0 to FDetails.Count - 1 do
  begin
    Detail := TCDMemTable(FDetails[I]);
    Values := nil;
    SetLength(Values, Detail.FLink.Fields.Count);
    for N := 0 to High(Values) do
      Values[N] := CDReadValue(TField(Detail.FLink.Fields[N]));
    Detail.DeleteLinked(Values);
  end;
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
begin
  for I := 0 to FDetails.Count - 1 do
    TCDMemTable(FDetails[I]).CancelUpdates;
  if State in dsEditModes then
    Cancel;
  if (State = dsInactive) or (FChanges.Count = 0) then
    Exit;
  DisableControls;
  Place := Bookmark;
  FCopying := True;
  FSettled := True;
  try
    ShowAll(True);
    for I := FChanges.Count - 1 downto 0 do
    begin
      Change := TCDChange(FChanges[I]);
      if Change.Dropped or (Change.Kind = ukDelete) then
        Continue;
      GotoBookmark(Change.Place);
      if Change.Kind = ukInsert then
        Delete
      else
      begin
        Edit;
        WriteValues(Change.Before);
      end;
    end;
    // Os apagados voltam na ordem em que saíram
    for I := 0 to FChanges.Count - 1 do
    begin
      Change := TCDChange(FChanges[I]);
      if Change.Dropped or (Change.Kind <> ukDelete) then
        Continue;
      inherited Append;
      WriteValues(Change.Before);
    end;
    ForgetChanges;
  finally
    FMasterValues := ReadMaster;
    ShowAll(False);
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

type
  { TSaving }

  // Uma das tabelas de uma gravação: a principal ou uma ligada a ela
  TSaving = class
    Table: TCDMemTable;
    Master: TSaving;
    Target: ICDChangeTarget;
    Place: TBookmark;
    // As exclusões vão à parte: os itens saem antes do pedido, e entram depois dele
    Deleted, Others: TCDChanges;
    constructor Create(ATable: TCDMemTable; AMaster: TSaving);
    destructor Destroy; override;
    procedure Collect;
    procedure Finish;
    procedure FollowMaster;
    procedure Save(AChanges: TCDChanges);
    procedure SelectFailed(const APlace: TBookmark);
  private
    FGiven: array of TCDValues; // os novos, com o número que a tabela deu
  end;

constructor TSaving.Create(ATable: TCDMemTable; AMaster: TSaving);
begin
  Table := ATable;
  Master := AMaster;
  Deleted := TCDChanges.Create;
  Others := TCDChanges.Create;
  Table.DisableControls;
  Place := Table.Bookmark;
  Table.FCopying := True;
  Table.FSettled := True;
  Table.ShowAll(True);
end;

destructor TSaving.Destroy;
begin
  if Table <> nil then
    Finish;
  Deleted.Free;
  Others.Free;
  inherited Destroy;
end;

// A tabela volta a mostrar o que mostrava, no mesmo registro
procedure TSaving.Finish;
begin
  try
    Table.FMasterValues := Table.ReadMaster;
    Table.ShowAll(False);
    if (Length(Place) > 0) and Table.BookmarkValid(Place) then
      Table.GotoBookmark(Place);
  finally
    Table.FSettled := False;
    Table.FCopying := False;
    Table.EnableControls;
  end;
end;

procedure TSaving.Collect;
const
  Order: array[0..2] of TUpdateKind = (ukDelete, ukModify, ukInsert);
var
  Change: TCDChange;
  I: Integer;
  Kind: TUpdateKind;
  List: TCDChanges;

  function Changed: Boolean;
  var
    N: Integer;
  begin
    Result := Change.Kind <> ukModify;
    for N := 0 to High(Change.Before) do
      Result := Result or not CDSameValue(Change.Before[N], Change.After[N]);
  end;

begin
  Table.ReadValues;
  SetLength(Deleted.Names, Length(Table.FColumns));
  for I := 0 to High(Table.FColumns) do
    Deleted.Names[I] := Table.FColumns[I].FieldName;
  Others.Names := Deleted.Names;
  for Kind in Order do
    for I := 0 to Table.FChanges.Count - 1 do
    begin
      Change := TCDChange(Table.FChanges[I]);
      if Change.Dropped or (Change.Kind <> Kind) then
        Continue;
      List := Deleted;
      if Kind <> ukDelete then
      begin
        List := Others;
        Table.GotoBookmark(Change.Place);
        Change.After := Table.ReadValues;
        if not Changed then
          Continue;
        if Kind = ukInsert then
        begin
          SetLength(FGiven, Length(FGiven) + 1);
          FGiven[High(FGiven)] := Copy(Change.After);
        end;
      end;
      SetLength(List.Items, Length(List.Items) + 1);
      List.Items[High(List.Items)] := Change;
    end;
end;

procedure TSaving.Save(AChanges: TCDChanges);
begin
  if AChanges.Items = nil then
    Exit;
  try
    Target.SaveChanges(AChanges);
  except
    if (AChanges.Failed <> nil) and (AChanges.Failed.Kind <> ukDelete) then
      SelectFailed(AChanges.Failed.Place);
    raise;
  end;
end;

// Com o erro em um item, a principal também vai para o pedido dele
procedure TSaving.SelectFailed(const APlace: TBookmark);
var
  I: Integer;
  Values: Variant;
begin
  Place := APlace;
  if Master = nil then
    Exit;
  Table.GotoBookmark(APlace);
  Values := VarArrayCreate([0, High(Table.FLinked)], varVariant);
  for I := 0 to High(Table.FLinked) do
    Values[I] := CDShownValue(CDReadValue(Table.FLinked[I]));
  if Length(Table.FLinked) = 1 then
    Values := Values[0];
  if Master.Table.Locate(Table.FMasterFields, Values, []) then
    Master.SelectFailed(Master.Table.Bookmark);
end;

// O banco acabou de dar um número a cada pedido novo: os itens passam a apontar para ele
procedure TSaving.FollowMaster;
var
  At, I, N, New: Integer;
  Change: TCDChange;
  Same: Boolean;
  Ours, Theirs: array of Integer;
  Saved: TCDChange;
begin
  if (Master = nil) or (Master.FGiven = nil) then
    Exit;
  Ours := nil;
  Theirs := nil;
  SetLength(Ours, Length(Table.FLinked));
  SetLength(Theirs, Length(Table.FLinked));
  for I := 0 to High(Ours) do
  begin
    Ours[I] := Others.IndexOf(Table.FLinked[I].FieldName);
    Theirs[I] := Master.Others.IndexOf(TField(Table.FLink.Fields[I]).FieldName);
    // Um campo calculado não tem o que acompanhar
    if (Ours[I] < 0) or (Theirs[I] < 0) then
      Exit;
  end;
  // As inclusões ficam no fim da lista
  New := Length(Master.Others.Items) - Length(Master.FGiven);
  for Change in Others.Items do
    for N := 0 to High(Master.FGiven) do
    begin
      Same := True;
      for At := 0 to High(Ours) do
        Same := Same and CDSameValue(Change.After[Ours[At]], Master.FGiven[N][Theirs[At]]);
      if not Same then
        Continue;
      Saved := Master.Others.Items[New + N];
      for At := 0 to High(Ours) do
        Change.After[Ours[At]] := Saved.After[Theirs[At]];
      Break;
    end;
end;

procedure TCDMemTable.ApplyUpdates(ATarget: TDataSet);
var
  All: TFPObjectList;
  Connection: TObject;
  I: Integer;
  Tables: TFPList;
  Total: Integer;

  // A principal antes das ligadas a ela
  procedure Gather(ATable: TCDMemTable);
  var
    N: Integer;
  begin
    if (ATable.State = dsInactive) or (Tables.IndexOf(ATable) >= 0) then
      Exit;
    Tables.Add(ATable);
    for N := 0 to ATable.FDetails.Count - 1 do
      Gather(TCDMemTable(ATable.FDetails[N]));
  end;

  function Saving(AIndex: Integer): TSaving;
  begin
    Result := TSaving(All[AIndex]);
  end;

  procedure Enter(ATable: TCDMemTable);
  var
    N: Integer;
    Item, Master: TSaving;
    Target: TDataSet;
  begin
    Master := nil;
    for N := 0 to All.Count - 1 do
      if Saving(N).Table = ATable.FMaster then
        Master := Saving(N);
    Item := TSaving.Create(ATable, Master);
    All.Add(Item);
    Target := ATable.FUpdateQuery;
    if (ATable = Self) and (ATarget <> nil) then
      Target := ATarget;
    if ATable.FChangeCount = 0 then
      Exit;
    if Target = nil then
      Refuse('Escolha em UpdateQuery de ' + ATable.Name + ' o TCDQuery ou o TCDTable que grava os registros dela');
    if not Supports(Target, ICDChangeTarget, Item.Target) then
      Refuse('Só um TCDQuery ou um TCDTable grava no banco, e ' + Target.Name + ' não é um deles');
    if Connection = nil then
      Connection := Item.Target.SaveConnection
    else if Connection <> Item.Target.SaveConnection then
      Refuse('Para gravar juntas, as consultas de ' + Name + ' e de ' + ATable.Name
        + ' precisam usar a mesma conexão');
    Item.Collect;
  end;

  procedure Save;
  var
    N: Integer;
    Target: ICDChangeTarget;
  begin
    Target := nil;
    for N := 0 to All.Count - 1 do
      if Target = nil then
        Target := Saving(N).Target;
    Target.BeginSave;
    try
      for N := All.Count - 1 downto 0 do
        Saving(N).Save(Saving(N).Deleted);
      for N := 0 to All.Count - 1 do
      begin
        Saving(N).FollowMaster;
        Saving(N).Save(Saving(N).Others);
      end;
      Target.EndSave(True);
    except
      Target.EndSave(False);
      raise;
    end;
  end;

begin
  if State = dsInactive then
    Refuse('Abra ' + Name + ' antes de gravar as mudanças');
  Tables := TFPList.Create;
  All := TFPObjectList.Create(True);
  try
    Gather(Self);
    Total := 0;
    for I := Tables.Count - 1 downto 0 do
    begin
      TCDMemTable(Tables[I]).CheckBrowseMode;
      Inc(Total, TCDMemTable(Tables[I]).FChangeCount);
    end;
    if Total = 0 then
      Exit;
    if FMaster <> nil then
      for I := 0 to FMaster.FChanges.Count - 1 do
        with TCDChange(FMaster.FChanges[I]) do
          if not Dropped and (Kind = ukInsert) then
            Refuse(FMaster.Name + ' tem registros novos, que o banco ainda não conhece. Use '
              + FMaster.Name + '.ApplyUpdates, que grava as duas tabelas juntas');
    Connection := nil;
    for I := 0 to Tables.Count - 1 do
      Enter(TCDMemTable(Tables[I]));
    Save;
    // Daqui em diante já está no banco
    try
      for I := 0 to All.Count - 1 do
        Saving(I).Table.Rewrite(Saving(I).Others);
    finally
      for I := 0 to All.Count - 1 do
        Saving(I).Table.ForgetChanges;
    end;
  finally
    // A principal primeiro: as outras mostram os registros dela
    while All.Count > 0 do
      All.Delete(0);
    All.Free;
    Tables.Free;
  end;
end;

{ A ligação com a tabela principal }

procedure TCDMasterLink.ActiveChanged;
var
  Field, Missing: String;
begin
  Missing := '';
  if Active then
    for Field in FieldNames.Split([';']) do
      if (Trim(Field) <> '') and (DataSet.FindField(Trim(Field)) = nil) then
        Missing := Trim(Field);
  if Missing <> '' then
    Refuse('A tabela principal não tem o campo "' + Missing + '", que está em MasterFields de ' + FTable.Name);
  inherited ActiveChanged;
  if Active and (DataSet is TCDMemTable) then
    FTable.SetMaster(TCDMemTable(DataSet))
  else
    FTable.SetMaster(nil);
end;

procedure TCDMasterLink.DoMasterChange;
begin
  FTable.MasterChanged;
end;

procedure TCDMasterLink.DoMasterDisable;
begin
  FTable.MasterChanged;
end;

procedure TCDMemTable.SetMaster(AValue: TCDMemTable);
begin
  if AValue = FMaster then
    Exit;
  if FMaster <> nil then
    FMaster.FDetails.Remove(Self);
  FMaster := AValue;
  if FMaster <> nil then
    FMaster.FDetails.Add(Self);
end;

function TCDMemTable.GetMasterSource: TDataSource;
begin
  Result := FMasterSource;
end;

procedure TCDMemTable.SetMasterSource(AValue: TDataSource);
begin
  if AValue = FMasterSource then
    Exit;
  if (AValue <> nil) and (AValue.DataSet = Self) then
    Refuse(AValue.Name + ' mostra a própria ' + Name + '. Escolha o da tabela principal');
  if FMasterSource <> nil then
    FMasterSource.RemoveFreeNotification(Self);
  FMasterSource := AValue;
  if FMasterSource <> nil then
    FMasterSource.FreeNotification(Self);
  LinkChanged;
end;

procedure TCDMemTable.SetMasterFields(const AValue: String);
begin
  FMasterFields := AValue;
  LinkChanged;
end;

procedure TCDMemTable.SetDetailFields(const AValue: String);
begin
  FDetailFields := AValue;
  LinkChanged;
end;

procedure TCDMemTable.SetUpdateQuery(AValue: TDataSet);
begin
  if AValue = FUpdateQuery then
    Exit;
  if FUpdateQuery <> nil then
    FUpdateQuery.RemoveFreeNotification(Self);
  FUpdateQuery := AValue;
  if FUpdateQuery <> nil then
    FUpdateQuery.FreeNotification(Self);
end;

procedure TCDMemTable.Notification(AComponent: TComponent; Operation: TOperation);
begin
  inherited Notification(AComponent, Operation);
  if Operation <> opRemove then
    Exit;
  if AComponent = FUpdateQuery then
    FUpdateQuery := nil;
  if AComponent = FMasterSource then
    MasterSource := nil;
end;

// No designer a ligação não funciona: ela tem as propriedades pela metade
function TCDMemTable.IsLinked: Boolean;
begin
  Result := (FMasterSource <> nil) and not (csDesigning in ComponentState);
end;

procedure TCDMemTable.LinkChanged;
begin
  if [csDesigning, csLoading, csDestroying] * ComponentState <> [] then
    Exit;
  if State <> dsInactive then
    CheckLink;
  FLink.DataSource := nil;
  FLink.FieldNames := FMasterFields;
  FLink.DataSource := FMasterSource;
  if State <> dsInactive then
  begin
    FMasterValues := ReadMaster;
    ApplyFilter;
  end;
end;

// Acha os campos daqui que combinam com os da principal
procedure TCDMemTable.CheckLink;
var
  Item: String;

  function Count(const AList: String): Integer;
  var
    One: String;
  begin
    Result := 0;
    for One in AList.Split([';']) do
      if Trim(One) <> '' then
        Inc(Result);
  end;

begin
  FLinked := nil;
  if not IsLinked then
    Exit;
  if Count(FMasterFields) = 0 then
    Refuse('Falta preencher MasterFields de ' + Name + ': o campo da tabela principal, como id');
  if Count(FDetailFields) = 0 then
    Refuse('Falta preencher DetailFields de ' + Name + ': o campo dela que guarda o número da '
      + 'principal, como pedido_id');
  if Count(FMasterFields) <> Count(FDetailFields) then
    Refuse('Em ' + Name + ', cada campo de MasterFields precisa do seu par em DetailFields, na '
      + 'mesma ordem. Agora estão assim: "' + FMasterFields + '" e "' + FDetailFields + '"');
  for Item in FDetailFields.Split([';']) do
  begin
    if Trim(Item) = '' then
      Continue;
    if FindField(Trim(Item)) = nil then
      Refuse(Name + ' não tem o campo "' + Trim(Item) + '", que está em DetailFields');
    SetLength(FLinked, Length(FLinked) + 1);
    FLinked[High(FLinked)] := FieldByName(Trim(Item));
  end;
end;

// Os valores que ligam ao registro atual da principal. Nada, se ela está fechada ou vazia
function TCDMemTable.ReadMaster: TCDValues;
var
  I: Integer;
begin
  Result := nil;
  if not IsLinked or not FLink.Active or (FLink.Fields.Count = 0)
    or (FLink.DataSet.IsEmpty and (FLink.DataSet.State <> dsInsert)) then
    Exit;
  SetLength(Result, FLink.Fields.Count);
  for I := 0 to High(Result) do
    Result[I] := CDReadValue(TField(FLink.Fields[I]));
end;

function TCDMemTable.BelongsTo(const AValues: TCDValues): Boolean;
var
  I: Integer;
begin
  Result := (AValues <> nil) and (Length(AValues) = Length(FLinked));
  for I := 0 to High(FLinked) do
    // Um vazio não liga a ninguém
    if Result then
      Result := not AValues[I].IsNull and CDSameValue(CDReadValue(FLinked[I]), AValues[I]);
end;

procedure TCDMemTable.MasterChanged;
var
  I: Integer;
  New: TCDValues;
  Same: Boolean;
begin
  if FCopying or (State = dsInactive) then
    Exit;
  New := ReadMaster;
  Same := Length(New) = Length(FMasterValues);
  if Same then
    for I := 0 to High(New) do
      Same := Same and CDSameValue(New[I], FMasterValues[I]);
  if Same then
    Exit;
  // O que estava sendo digitado é do registro de antes
  CheckBrowseMode;
  FMasterValues := New;
  First;
end;

procedure TCDMemTable.SetFiltered(Value: Boolean);
begin
  FWantFiltered := Value;
  ApplyFilter;
end;

// Mostra tudo por um momento, sem perder o filtro nem a ligação
procedure TCDMemTable.ShowAll(AValue: Boolean);
begin
  FShowAll := AValue;
  ApplyFilter;
end;

procedure TCDMemTable.ApplyFilter;
var
  New: Boolean;
begin
  New := not FShowAll and (FWantFiltered or IsLinked);
  if New <> inherited Filtered then
    inherited SetFiltered(New)
  else if New and (State = dsBrowse) then
    Resync([]);
end;

// Os itens saem junto com o pedido
procedure TCDMemTable.DeleteLinked(const AValues: TCDValues);
begin
  if State = dsInactive then
    Exit;
  if State in dsEditModes then
    Cancel;
  DisableControls;
  FCopying := True;
  try
    ShowAll(True);
    First;
    while not EOF do
      if BelongsTo(AValues) then
        Delete
      else
        Next;
    ShowAll(False);
    First;
  finally
    FCopying := False;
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
  I, N: Integer;

  // Só leitura é para quem digita
  procedure Give(AField: TField; AValue: Integer);
  var
    WasReadOnly: Boolean;
  begin
    WasReadOnly := AField.ReadOnly;
    AField.ReadOnly := False;
    AField.AsInteger := AValue;
    AField.ReadOnly := WasReadOnly;
  end;

begin
  FGivenID := 0;
  for I := 0 to Fields.Count - 1 do
    if Fields[I].DataType = ftAutoInc then
    begin
      Give(Fields[I], FNextID);
      FGivenID := FNextID;
    end;
  if FCopying then
    Exit;
  // Os itens precisam de um número já. Um negativo mostra que o banco ainda vai dar o de verdade
  for N := 0 to FDetails.Count - 1 do
    with TCDMemTable(FDetails[N]).FLink do
      if (Fields.Count = 1) and (TField(Fields[0]).DataType in [ftSmallint, ftInteger, ftLargeint])
        and TField(Fields[0]).IsNull and (TField(Fields[0]).DataSet = Self) then
      begin
        Dec(FTemporaryID);
        FGivenID := FTemporaryID;
        Give(TField(Fields[0]), FTemporaryID);
      end;
  for I := 0 to High(FLinked) do
    if I <= High(FMasterValues) then
      CDWriteValue(FLinked[I], FMasterValues[I]);
  CDWriteDefaults(Self);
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
begin
  CheckBrowseMode;
  DisableControls;
  FCopying := True;
  FSettled := ASettled;
  try
    ShowAll(True);
    CopyRecords(ASource, Self);
  finally
    ShowAll(False);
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
    FCopying := True;
    try
      ShowAll(True);
      CopyRecords(Self, Store);
    finally
      ShowAll(False);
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
