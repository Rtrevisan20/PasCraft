unit CraftDAC.Table;

{$mode objfpc}{$H+}

{
  TCDTable: abre uma tabela, ou uma view, pelo nome, sem escrever SQL.

  Traz a tabela inteira. Em uma tabela grande, use ServerFilter com ServerFiltered, que é o "where" e
  roda no banco, ou um TCDQuery. Filter, ao contrário, escolhe entre os registros que já vieram.

  Para mostrar só os registros da tabela principal, informe MasterSource, os campos dela em
  MasterFields e os que combinam com eles aqui em DetailFields. Um registro novo já nasce ligado.

  Herda do TCDQuery porque o SQLdb só cuida bem de quem é TSQLQuery.
}

interface

uses
  Classes, SysUtils, DB, CraftDAC.Driver, CraftDAC.DB;

type

  { TCDTable }

  /// <summary>Abre uma tabela, ou uma view, pelo nome, sem escrever SQL. Traz a tabela inteira: em
  /// uma grande, use ServerFilter com ServerFiltered, que roda no banco, ou um TCDQuery.</summary>
  TCDTable = class(TCDQuery)
  private
    FDetailFields, FMasterFields, FTable: String;
    // O SQL já montado, e para quais propriedades: achar os nomes pode custar uma consulta
    FBuilt, FBuiltFor: String;
    // Os campos aos pares: o da principal e o daqui
    procedure Pairs(out AMaster, ADetail: TStringArray);
    // O nome como o banco o escreve, já entre aspas. Com ATable, é o de um campo dela.
    function RealName(const AName: String; const ATable: String = ''): String;
    procedure SetDetailFields(const AValue: String);
    procedure SetMasterFields(const AValue: String);
    procedure SetTable(const AValue: String);
  protected
    procedure BuildSQL; override;
    procedure ReplaceSQL(const ASQL: String); override;
    procedure DoOnNewRecord; override;
  published
    /// <summary>O nome da tabela ou da view. Pode vir com o esquema na frente:
    /// vendas.pedido.</summary>
    property TableName: String read FTable write SetTable;
    /// <summary>Os campos daqui que combinam com os de MasterFields, na mesma ordem. Mais de um se
    /// separa com ponto e vírgula.</summary>
    property DetailFields: String read FDetailFields write SetDetailFields;
    /// <summary>Os campos da tabela principal, a de MasterSource, que fazem a ligação. Mais de um
    /// se separa com ponto e vírgula.</summary>
    property MasterFields: String read FMasterFields write SetMasterFields;
    /// <summary>Montados aqui, a partir das outras propriedades. O designer não mostra, e o
    /// formulário não guarda.</summary>
    property Params stored False;
    /// <summary>Montado aqui, a partir de TableName. O designer não mostra, e o formulário não
    /// guarda.</summary>
    property SQL stored False;
  end;

implementation

{ TCDTable }

procedure TCDTable.SetTable(const AValue: String);
begin
  if AValue = FTable then
    Exit;
  Close;
  FTable := AValue;
end;

procedure TCDTable.SetDetailFields(const AValue: String);
begin
  if AValue = FDetailFields then
    Exit;
  Close;
  FDetailFields := AValue;
end;

procedure TCDTable.SetMasterFields(const AValue: String);
begin
  if AValue = FMasterFields then
    Exit;
  Close;
  FMasterFields := AValue;
end;

procedure TCDTable.Pairs(out AMaster, ADetail: TStringArray);

  function Names(const AList: String): TStringArray;
  var
    Name: String;
  begin
    Result := nil;
    for Name in AList.Split([';']) do
      if Trim(Name) <> '' then
      begin
        SetLength(Result, Length(Result) + 1);
        Result[High(Result)] := Trim(Name);
      end;
  end;

begin
  AMaster := nil;
  ADetail := nil;
  if MasterSource = nil then
    Exit;
  AMaster := Names(FMasterFields);
  ADetail := Names(FDetailFields);
  if (AMaster = nil) and (ADetail = nil) then
    raise ECDDatabaseError.Create(ekOption, 'Falta dizer como a tabela ' + FTable + ' se liga à '
      + 'principal. Em MasterFields, ponha o campo da tabela principal, como id. Em DetailFields, o '
      + 'campo de ' + FTable + ' que guarda esse valor, como cliente_id');
  if AMaster = nil then
    raise ECDDatabaseError.Create(ekOption, 'Falta preencher MasterFields na tabela ' + FTable
      + ': o campo da tabela principal que combina com ' + FDetailFields + ', como id');
  if ADetail = nil then
    raise ECDDatabaseError.Create(ekOption, 'Falta preencher DetailFields na tabela ' + FTable
      + ': o campo dela que guarda o ' + FMasterFields + ' da tabela principal, como cliente_id');
  if Length(AMaster) <> Length(ADetail) then
    raise ECDDatabaseError.Create(ekOption, 'Na tabela ' + FTable + ', cada campo de MasterFields '
      + 'precisa do seu par em DetailFields, na mesma ordem. Agora estão assim: "' + FMasterFields
      + '" e "' + FDetailFields + '"');
end;

function TCDTable.RealName(const AName: String; const ATable: String): String;
var
  I: Integer;
  List: TStringList;
  Usual: String;
begin
  // Quem já pôs as aspas sabe o nome exato
  if (Pos('"', AName) > 0) or (Pos('`', AName) > 0) then
    Exit(AName);
  // Sem aspas, o PostgreSQL guarda os nomes em minúsculas e o Firebird em maiúsculas
  case Connection.Database of
    dkPostgreSQL: Usual := LowerCase(AName);
    dkFirebird: Usual := UpperCase(AName);
  else
    Usual := AName;
  end;
  if Usual <> AName then
  begin
    List := TStringList.Create;
    try
      if ATable = '' then
        Connection.GetTableNames(List)
      else
        Connection.GetFieldNames(ATable, List);
      List.CaseSensitive := True;
      if List.IndexOf(AName) >= 0 then
        Usual := AName
      else if List.IndexOf(Usual) < 0 then
        // Criado com aspas e misturando maiúsculas e minúsculas
        for I := 0 to List.Count - 1 do
          if SameText(List[I], AName) then
          begin
            Usual := List[I];
            Break;
          end;
    finally
      List.Free;
    end;
  end;
  Result := Connection.QuoteName(Usual);
end;

procedure TCDTable.BuildSQL;
var
  I: Integer;
  Detail, Master, Parts: TStringArray;
  Source, Key, Table, Where: String;
  C: Char;
begin
  Table := Trim(FTable);
  if Table = '' then
    raise ECDDatabaseError.Create(ekOption, 'Informe a tabela em TableName');
  Pairs(Master, Detail);
  // Sem isto a tabela abriria vazia, sem dizer por quê
  if (Master <> nil) and (MasterSource.DataSet <> nil) and MasterSource.DataSet.Active then
    for Key in Master do
      if MasterSource.DataSet.FindField(Key) = nil then
        raise ECDDatabaseError.Create(ekOption, 'A tabela principal não tem o campo "' + Key
          + '", que está em MasterFields da tabela ' + FTable);
  Key := Format('%p|%d|%s|%s|%s', [Pointer(Connection), Ord(Connection.Database), Table,
    ''.Join(';', Master), ''.Join(';', Detail)]);
  if Key = FBuiltFor then
  begin
    if Trim(SQL.Text) <> FBuilt then
      SQL.Text := FBuilt;
    Exit;
  end;
  Parts := Table.Split(['.']);
  if (Pos('"', Table) > 0) or (Pos('`', Table) > 0) or (Length(Parts) <> 2) then
    Source := RealName(Table)
  else if Connection.Database = dkSQLite then
    // Com aspas, o SQLdb não acha a chave da tabela
    Source := Table
  else
    Source := RealName(Parts[0]) + '.' + RealName(Parts[1]);
  Where := '';
  for I := 0 to High(Master) do
  begin
    for C in Master[I] do
      if not (C in ['A'..'Z', 'a'..'z', '0'..'9', '_']) then
        raise ECDDatabaseError.Create(ekOption, 'O campo "' + Master[I] + '", de MasterFields, só '
          + 'pode ter letras sem acento, números e "_". Use um TCDQuery com um apelido para ele');
    if Where <> '' then
      Where := Where + ' and ';
    Where := Where + RealName(Detail[I], Table) + ' = :' + Master[I];
  end;
  FBuilt := 'select * from ' + Source;
  if Where <> '' then
    FBuilt := FBuilt + ' where ' + Where;
  SQL.Text := FBuilt;
  FBuiltFor := Key;
end;

procedure TCDTable.ReplaceSQL(const ASQL: String);
begin
  raise ECDDatabaseError.Create(ekOption, 'Um TCDTable abre a tabela de TableName e não recebe SQL. '
    + 'Use um TCDQuery', 0, '', ASQL);
end;

procedure TCDTable.DoOnNewRecord;
var
  I: Integer;
  Detail, Master: TStringArray;
begin
  Pairs(Master, Detail);
  if (Master <> nil) and (MasterSource.DataSet <> nil) and MasterSource.DataSet.Active then
    for I := 0 to High(Master) do
      FieldByName(Detail[I]).Value := MasterSource.DataSet.FieldByName(Master[I]).Value;
  inherited DoOnNewRecord;
end;

end.
