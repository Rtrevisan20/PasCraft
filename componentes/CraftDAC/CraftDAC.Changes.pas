unit CraftDAC.Changes;

{$mode objfpc}{$H+}

{ As mudanças de uma tabela na memória, para uma consulta gravar no banco. Fica à parte para o
  TCDMemTable não levar os bancos para dentro de um programa que não usa nenhum. }

interface

uses
  Classes, SysUtils, Variants, DB, FmtBCD;

type
  { TCDValue }

  // O valor de um campo, sem perder a parte que um Variant perderia
  TCDValue = record
    IsNull: Boolean;
    Data: Variant;
    Bytes: TBytes; // só em um campo de arquivo ou imagem
  end;

  TCDValues = array of TCDValue;

  { TCDChange }

  TCDChange = class
  public
    Kind: TUpdateKind;
    Place: TBookmark;
    // Como o registro era. Vazio em um registro novo
    Before: TCDValues;
    // Como ele está e, depois de gravar, como ficou no banco. Vazio em um apagado
    After: TCDValues;
    // O número que a tabela deu a um registro novo: quem dá o de verdade é o banco
    GivenID: Int64;
    // Um registro novo que foi apagado: não há o que gravar
    Dropped: Boolean;
  end;

  { TCDChanges }

  TCDChanges = class
  public
    // Os campos, na ordem dos valores
    Names: array of String;
    // As exclusões primeiro, e as inclusões no fim: um valor único pode passar de um para outro
    Items: array of TCDChange;
    // A mudança que o banco não aceitou
    Failed: TCDChange;
    function IndexOf(const AName: String): Integer;
  end;

  { ICDChangeTarget }

  ICDChangeTarget = interface
    ['{6B0E6C1E-6C0B-4B0E-9C55-4C1F6F0A7D21}']
    // Grava todas, ou nenhuma
    procedure SaveChanges(AChanges: TCDChanges);
  end;

function CDReadValue(AField: TField): TCDValue;
procedure CDWriteValue(AField: TField; const AValue: TCDValue);
function CDSameValue(const A, B: TCDValue): Boolean;
// Para mostrar em um conflito
function CDShownValue(const AValue: TCDValue): Variant;

implementation

const
  TextTypes = [ftString, ftFixedChar, ftWideString, ftFixedWideChar, ftMemo, ftWideMemo];
  WholeTypes = [ftSmallint, ftInteger, ftWord, ftAutoInc, ftLargeint];
  DateTypes = [ftDate, ftTime, ftDateTime, ftTimeStamp];

function CDReadValue(AField: TField): TCDValue;
begin
  Result := Default(TCDValue);
  Result.Data := Null;
  Result.IsNull := AField.IsNull;
  if Result.IsNull then
    Exit;
  if AField.DataType in TextTypes then
    Result.Data := AField.AsUnicodeString
  else if AField.DataType in WholeTypes then
    Result.Data := AField.AsLargeInt
  else if AField.DataType in DateTypes then
    Result.Data := VarFromDateTime(AField.AsDateTime)
  else
    case AField.DataType of
      ftFloat, ftCurrency: Result.Data := AField.AsFloat;
      ftBCD: Result.Data := AField.AsCurrency;
      ftFMTBcd: Result.Data := VarFMTBcdCreate(AField.AsBCD);
      ftBoolean: Result.Data := AField.AsBoolean;
    else
      if (AField is TBlobField) or (AField is TBinaryField) then
        Result.Bytes := AField.AsBytes
      else
        Result.Data := AField.Value;
    end;
end;

procedure CDWriteValue(AField: TField; const AValue: TCDValue);
var
  Stream: TBytesStream;
begin
  if AValue.IsNull then
    AField.Clear
  else if AField.DataType in TextTypes then
    AField.AsUnicodeString := UnicodeString(AValue.Data)
  else if VarIsNull(AValue.Data) then
  begin
    if AField is TBlobField then
    begin
      Stream := TBytesStream.Create(AValue.Bytes);
      try
        TBlobField(AField).LoadFromStream(Stream);
      finally
        Stream.Free;
      end;
    end
    else
      AField.AsBytes := AValue.Bytes;
  end
  else if AField.DataType in WholeTypes then
    AField.AsLargeInt := AValue.Data
  else if AField.DataType in DateTypes then
    AField.AsDateTime := VarToDateTime(AValue.Data)
  else
    case AField.DataType of
      ftFloat, ftCurrency: AField.AsFloat := AValue.Data;
      ftBCD: AField.AsCurrency := AValue.Data;
      ftFMTBcd: AField.AsBCD := VarToBCD(AValue.Data);
      ftBoolean: AField.AsBoolean := AValue.Data;
    else
      AField.Value := AValue.Data;
    end;
end;

function CDSameValue(const A, B: TCDValue): Boolean;
var
  X, Y: Double;
begin
  if A.IsNull or B.IsNull then
    Exit(A.IsNull and B.IsNull);
  if VarIsNull(A.Data) or VarIsNull(B.Data) then
    Exit(VarIsNull(A.Data) and VarIsNull(B.Data) and (Length(A.Bytes) = Length(B.Bytes))
      and ((Length(A.Bytes) = 0) or CompareMem(@A.Bytes[0], @B.Bytes[0], Length(A.Bytes))));
  if VarIsType(A.Data, varDate) or VarIsType(B.Data, varDate) then
    // Nem todo banco guarda os milésimos
    Exit(VarToStr(A.Data) = VarToStr(B.Data));
  if VarIsOrdinal(A.Data) and VarIsOrdinal(B.Data) or VarIsFMTBcd(A.Data) and VarIsFMTBcd(B.Data) then
    Exit(A.Data = B.Data);
  if VarIsStr(A.Data) or VarIsStr(B.Data) then
    Exit(VarToUnicodeStr(A.Data) = VarToUnicodeStr(B.Data));
  X := A.Data;
  Y := B.Data;
  // O mesmo valor em um tipo exato e em um que não é difere na última casa
  Result := Abs(X - Y) <= 1E-14 * (Abs(X) + Abs(Y));
end;

function CDShownValue(const AValue: TCDValue): Variant;
begin
  if not AValue.IsNull and VarIsNull(AValue.Data) then
    Result := '(' + IntToStr(Length(AValue.Bytes)) + ' bytes)'
  else if VarIsStr(AValue.Data) then
    Result := UTF8Encode(UnicodeString(AValue.Data))
  else
    Result := AValue.Data;
end;

{ TCDChanges }

function TCDChanges.IndexOf(const AName: String): Integer;
begin
  for Result := 0 to High(Names) do
    if SameText(Names[Result], AName) then
      Exit;
  Result := -1;
end;

end.
