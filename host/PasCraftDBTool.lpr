program PasCraftDBTool;

{$mode objfpc}{$H+}

{
  Fala com o banco no lugar da IDE: um servidor que não responde trava só este programa, e a IDE
  pode encerrá-lo. Lê um pedido em JSON da entrada, responde em JSON na saída e termina.

    connection  o TPcConnection, no texto do .lfm
    set         propriedades a trocar antes de abrir: nome e texto
    cmd         "test", "tables" ou "query"
    sql, params, limit  só em "query"

  Nada do que um comando muda fica no banco: tudo é desfeito no fim.
}

uses
  Classes, SysUtils, StrUtils, TypInfo, DB, sqldb, fpjson, jsonparser, PasCraftDBDriver,
  PasCraftDBSQLite, PasCraftDB;

const
  MaxText = 200;
  // O que uma transação desfaz. Os outros comandos ficam para o programa.
  Allowed: array[0..9] of String = ('SELECT', 'WITH', 'VALUES', 'SHOW', 'EXPLAIN', 'DESCRIBE',
    'INSERT', 'UPDATE', 'DELETE', 'MERGE');

type

  { TReaderEvents }

  TReaderEvents = class
    procedure Error(Reader: TReader; const Message: String; var Handled: Boolean);
  end;

procedure TReaderEvents.Error(Reader: TReader; const Message: String; var Handled: Boolean);
begin
  // Um evento aponta para um método do formulário, que aqui não existe
  Handled := True;
end;

procedure SetValue(AObject: TObject; AName: String; const AValue: String);
var
  Dot: SizeInt;
  Info: PPropInfo;
begin
  Dot := Pos('.', AName);
  if Dot > 0 then
  begin
    AObject := GetObjectProp(AObject, Copy(AName, 1, Dot - 1));
    Delete(AName, 1, Dot);
  end;
  Info := GetPropInfo(AObject, AName);
  if Info = nil then
    raise EPcDatabaseError.Create(ekOption, 'Propriedade desconhecida: ' + AName);
  case Info^.PropType^.Kind of
    tkInteger: SetOrdProp(AObject, Info, StrToInt(Trim(AValue)));
    tkEnumeration, tkBool: SetEnumProp(AObject, Info, AValue);
  else
    SetStrProp(AObject, Info, AValue);
  end;
end;

procedure ReadConnection(AConnection: TPcConnection; const AText: String);
var
  Binary: TMemoryStream;
  Events: TReaderEvents;
  I: Integer;
  Lines: TStringList;
  Reader: TReader;
  Source: TStringStream;
begin
  Lines := TStringList.Create;
  Binary := TMemoryStream.Create;
  Events := TReaderEvents.Create;
  try
    Lines.Text := AText;
    // Quem abre é este programa, na hora certa
    for I := Lines.Count - 1 downto 0 do
      if StartsText('Connected =', Trim(Lines[I])) then
        Lines.Delete(I);
    Source := TStringStream.Create(Lines.Text);
    try
      ObjectTextToBinary(Source, Binary);
    finally
      Source.Free;
    end;
    Binary.Position := 0;
    Reader := TReader.Create(Binary, 4096);
    try
      Reader.OnError := @Events.Error;
      Reader.ReadRootComponent(AConnection);
    finally
      Reader.Free;
    end;
  finally
    Events.Free;
    Binary.Free;
    Lines.Free;
  end;
end;

function FirstWord(const ASQL: String): String;
var
  I, Start: Integer;
begin
  I := 1;
  while I <= Length(ASQL) do
    if Copy(ASQL, I, 2) = '--' then
      while (I <= Length(ASQL)) and (ASQL[I] <> #10) do
        Inc(I)
    else if Copy(ASQL, I, 2) = '/*' then
    begin
      I := PosEx('*/', ASQL, I + 2);
      if I = 0 then
        Exit('');
      Inc(I, 2);
    end
    else if ASQL[I] in [#9, #10, #13, ' ', '('] then
      Inc(I)
    else
      Break;
  Start := I;
  while (I <= Length(ASQL)) and (ASQL[I] in ['A'..'Z', 'a'..'z', '_']) do
    Inc(I);
  Result := UpperCase(Copy(ASQL, Start, I - Start));
end;

// O tipo vem do jeito de escrever. Entre aspas é sempre texto.
procedure SetParam(AParam: TParam; const AText: String);
var
  Date: TDateTime;
  Format: TFormatSettings;
  Number: Int64;
  Real: Double;
begin
  Format := DefaultFormatSettings;
  Format.DecimalSeparator := '.';
  Format.DateSeparator := '-';
  Format.TimeSeparator := ':';
  Format.ShortDateFormat := 'yyyy-mm-dd';
  if AText = '' then
  begin
    AParam.DataType := ftString;
    AParam.Clear;
  end
  else if (Length(AText) > 1) and (AText[1] = '''') and (AText[Length(AText)] = '''') then
    AParam.AsString := StringReplace(Copy(AText, 2, Length(AText) - 2), '''''', '''', [rfReplaceAll])
  else if (Length(AText) > 1) and (AText[1] = '0') and (AText[2] in ['0'..'9']) then
    AParam.AsString := AText
  else if TryStrToInt64(AText, Number) and (AText[1] in ['0'..'9', '-']) then
  begin
    if (Number >= Low(Integer)) and (Number <= High(Integer)) then
      AParam.AsInteger := Number
    else
      AParam.AsLargeInt := Number;
  end
  else if (AText[1] in ['0'..'9', '-']) and TryStrToFloat(AText, Real, Format) then
    AParam.AsFloat := Real
  else if (Length(AText) = 10) and (AText[5] = '-') and TryStrToDate(AText, Date, Format) then
    AParam.AsDate := Date
  else if (Length(AText) >= 16) and (AText[5] = '-') and TryStrToDateTime(AText, Date, Format) then
    AParam.AsDateTime := Date
  else
    AParam.AsString := AText;
end;

function Shown(AField: TField): TJSONData;
var
  Text: String;
begin
  if AField.IsNull then
    Exit(TJSONNull.Create);
  case AField.DataType of
    ftBlob, ftBytes, ftVarBytes, ftGraphic: Text := '(' + IntToStr(Length(AField.AsBytes)) + ' bytes)';
    ftDate: Text := FormatDateTime('yyyy-mm-dd', AField.AsDateTime);
    ftDateTime, ftTimeStamp: Text := FormatDateTime('yyyy-mm-dd hh:nn:ss', AField.AsDateTime);
    ftTime: Text := FormatDateTime('hh:nn:ss', AField.AsDateTime);
  else
    Text := AField.AsString;
  end;
  if Utf8CodePointLen(PChar(Text), Length(Text), False) < 0 then
    Text := '(texto em outra codificação)'
  else if Length(Text) > MaxText then
    Text := String(Copy(UnicodeString(Text), 1, MaxText)) + '...';
  Result := TJSONString.Create(Text);
end;

procedure Query(AConnection: TPcConnection; ARequest, AReply: TJSONObject);
var
  Columns, Row, Rows: TJSONArray;
  I, Limit: Integer;
  Missing: TJSONArray;
  Q: TPcQuery;
  Values: TJSONObject;
  Word: String;
begin
  Q := TPcQuery.Create(nil);
  try
    Q.Connection := AConnection;
    Q.SQL.Text := ARequest.Get('sql', '');
    Word := FirstWord(Q.SQL.Text);
    if Word = '' then
      raise EPcDatabaseError.Create(ekSQL, 'Escreva um comando SQL');
    if AnsiIndexStr(Word, Allowed) < 0 then
      raise EPcDatabaseError.Create(ekSQL, 'O teste não executa ' + Word
        + ', porque nem todo banco consegue desfazer esse comando. No programa ele funciona');
    Values := ARequest.Get('params', TJSONObject(nil));
    Missing := TJSONArray.Create;
    AReply.Add('missing', Missing);
    for I := 0 to Q.Params.Count - 1 do
      if (Values <> nil) and (Values.IndexOfName(Q.Params[I].Name) >= 0) then
        SetParam(Q.Params[I], Values.Get(Q.Params[I].Name, ''))
      else
        Missing.Add(Q.Params[I].Name);
    if Missing.Count > 0 then
      Exit;
    Limit := ARequest.Get('limit', 200);
    AConnection.StartTransaction;
    try
      case Word of
        'INSERT', 'UPDATE', 'DELETE', 'MERGE':
          if Pos('RETURNING', UpperCase(Q.SQL.Text)) = 0 then
          begin
            Q.ExecSQL;
            AReply.Add('affected', Q.RowsAffected);
            Exit;
          end;
      end;
      // Um registro a mais, só para saber se há outros
      Q.Options := Q.Options - [sqoKeepOpenOnCommit];
      Q.PacketRecords := Limit + 1;
      Q.Open;
      Columns := TJSONArray.Create;
      AReply.Add('columns', Columns);
      for I := 0 to Q.Fields.Count - 1 do
        Columns.Add(Q.Fields[I].FieldName);
      Rows := TJSONArray.Create;
      AReply.Add('rows', Rows);
      while not Q.EOF and (Rows.Count < Limit) do
      begin
        Row := TJSONArray.Create;
        Rows.Add(Row);
        for I := 0 to Q.Fields.Count - 1 do
          Row.Add(Shown(Q.Fields[I]));
        Q.Next;
      end;
      AReply.Add('more', not Q.EOF);
    finally
      Q.Close;
      AConnection.Rollback;
    end;
  finally
    Q.Free;
  end;
end;

procedure Tables(AConnection: TPcConnection; AReply: TJSONObject);
const
  Queries: array[TPcDatabaseKind] of String = (
    'select m.name, p.name from sqlite_master m join pragma_table_info(m.name) p '
      + 'where m.type in (''table'', ''view'') and m.name not like ''sqlite_%'' order by m.name, p.cid',
    'select case when table_schema = current_schema() then '''' else table_schema || ''.'' end '
      + '|| table_name, column_name from information_schema.columns '
      + 'where table_schema not in (''pg_catalog'', ''information_schema'') order by 1, ordinal_position',
    'select trim(f.rdb$relation_name), trim(f.rdb$field_name) from rdb$relation_fields f '
      + 'join rdb$relations r on r.rdb$relation_name = f.rdb$relation_name '
      + 'where coalesce(r.rdb$system_flag, 0) = 0 order by 1, f.rdb$field_position',
    'select table_name, column_name from information_schema.columns '
      + 'where table_schema = database() order by table_name, ordinal_position');
var
  Columns, List: TJSONArray;
  Last: String;
  Q: TPcQuery;
begin
  List := TJSONArray.Create;
  AReply.Add('tables', List);
  Columns := nil;
  Last := '';
  Q := TPcQuery.Create(nil);
  try
    Q.Connection := AConnection;
    Q.SQL.Text := Queries[AConnection.Database];
    Q.Open;
    while not Q.EOF do
    begin
      if (Columns = nil) or (Q.Fields[0].AsString <> Last) then
      begin
        Last := Q.Fields[0].AsString;
        Columns := TJSONArray.Create;
        List.Add(TJSONObject.Create(['name', Last, 'columns', Columns]));
      end;
      Columns.Add(Q.Fields[1].AsString);
      Q.Next;
    end;
  finally
    Q.Free;
  end;
end;

function ReadAll: String;
var
  Input: THandleStream;
  Text: TStringStream;
begin
  Input := THandleStream.Create(StdInputHandle);
  Text := TStringStream.Create('');
  try
    Text.CopyFrom(Input, 0);
    Result := Text.DataString;
  finally
    Text.Free;
    Input.Free;
  end;
end;

procedure Run(ARequest, AReply: TJSONObject);
var
  Changes: TJSONObject;
  Connection: TPcConnection;
  I: Integer;
  Start: QWord;
begin
  Connection := TPcConnection.Create(nil);
  try
    ReadConnection(Connection, ARequest.Get('connection', ''));
    Changes := ARequest.Get('set', TJSONObject(nil));
    if Changes <> nil then
      for I := 0 to Changes.Count - 1 do
        SetValue(Connection, Changes.Names[I], Changes.Items[I].AsString);
    if Connection.Database = dkSQLite then
    begin
      // Testar não cria o banco nem muda como o arquivo dele funciona
      if Connection.SQLite.CreateIfMissing and not FileExists(Connection.DatabaseName) then
        raise EPcDatabaseError.Create(ekConnection, 'O arquivo ainda não existe. O programa vai criá-lo');
      Connection.SQLite.CreateIfMissing := False;
      Connection.SQLite.Journal := sjKeep;
    end;
    Start := GetTickCount64;
    Connection.Open;
    case ARequest.Get('cmd', '') of
      'tables': Tables(Connection, AReply);
      'query': Query(Connection, ARequest, AReply);
    end;
    AReply.Add('ms', Int64(GetTickCount64 - Start));
  finally
    Connection.Free;
  end;
end;

var
  Answer: RawByteString;
  Output: THandleStream;
  Reply: TJSONObject;
  Request: TJSONData;
begin
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  Reply := TJSONObject.Create;
  Request := nil;
  try
    Request := GetJSON(ReadAll);
    Run(Request as TJSONObject, Reply);
  except
    on E: Exception do
    begin
      Reply.Clear;
      Reply.Add('error', E.Message);
    end;
  end;
  Answer := Reply.AsJSON;
  Output := THandleStream.Create(StdOutputHandle);
  Output.WriteBuffer(Answer[1], Length(Answer));
  Output.Free;
  Request.Free;
  Reply.Free;
end.
