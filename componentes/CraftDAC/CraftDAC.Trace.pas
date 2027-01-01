unit CraftDAC.Trace;

{$mode objfpc}{$H+}
{$modeswitch advancedrecords}

{
  Acompanha cada comando que vai para o banco: o texto, os valores, quantos registros e o tempo.

  O tempo soma enviar o comando e trazer os registros. No SQLite, é na leitura que ele trabalha.
}

interface

uses
  Classes, SysUtils, DB, sqldb;

type
  /// <summary>O que foi: um comando, o começo ou o fim de uma transação, ou uma pergunta do próprio
  /// SQLdb.</summary>
  TCDMonitorKind = (
    mkCommand,
    mkStart, mkCommit, mkRollback, // de uma transação que o programa abriu
    mkInternal);                   // o que o SQLdb pergunta sozinho, como quais são as chaves

  { TCDMonitorCommand }

  /// <summary>Um comando que foi para o banco: o texto, os valores, o tempo e o erro.</summary>
  TCDMonitorCommand = record
    /// <summary>O que foi: mkCommand, mkStart, mkCommit, mkRollback ou mkInternal.</summary>
    Kind: TCDMonitorKind;
    /// <summary>O texto do comando.</summary>
    SQL: String;
    /// <summary>Os valores dos parâmetros: id=1, nome='Ana'.</summary>
    Values: String;
    /// <summary>Quantos registros foram lidos ou mudados. -1 quando o banco não diz.</summary>
    Rows: Int64;
    /// <summary>O tempo, em milésimos de segundo. Soma enviar o comando e trazer os
    /// registros.</summary>
    Elapsed: Double;
    /// <summary>A mensagem do banco, ou vazio se deu certo.</summary>
    Error: String;
    /// <summary>Quando foi.</summary>
    When: TDateTime;
    /// <summary>Tudo em uma linha, para mostrar ou gravar.</summary>
    function Text: String;
  end;

  TCDTraceEvent = procedure(const ACommand: TCDMonitorCommand) of object;

  { TCDTrace }

  TCDTrace = class
  private
    FCursors: TList;
    FOnCommand: TCDTraceEvent;
    function Find(ACursor: TSQLCursor; ACreate: Boolean): TObject;
    procedure Finish(AItem: TObject);
  public
    constructor Create;
    destructor Destroy; override;
    procedure Prepared(ACursor: TSQLCursor; const ASQL: String);
    procedure Unprepared(ACursor: TSQLCursor);
    // Depois de executar. Uma consulta só é avisada quando os registros acabam
    procedure Executed(ACursor: TSQLCursor; AParams: TParams; const AStart: Int64; ARows: Int64;
      const AError: String);
    procedure Fetched(ACursor: TSQLCursor; const AStart: Int64; AMore: Boolean; const AError: String);
    // Um que não passa pelos comandos preparados
    procedure Add(AKind: TCDMonitorKind; const ASQL: String; const AStart: Int64; const AError: String = '');
    // Vazio quando ninguém acompanha
    property OnCommand: TCDTraceEvent read FOnCommand write FOnCommand;
  end;

// Para medir um tempo, em unidades do próprio relógio
function CDClock: Int64;
function CDElapsed(const AStart: Int64): Double;

implementation

uses
  {$IFDEF WINDOWS}Windows,{$ENDIF} StrUtils, Variants;

const
  // Um texto enorme não cabe em uma linha
  MaxValue = 200;

type
  TItem = class
    Cursor: TSQLCursor;
    Command: TCDMonitorCommand;
    Pending: Boolean;
  end;

function CDClock: Int64;
begin
  {$IFDEF WINDOWS}
  Result := 0;
  QueryPerformanceCounter(Result);
  {$ELSE}
  Result := GetTickCount64;
  {$ENDIF}
end;

function CDElapsed(const AStart: Int64): Double;
{$IFDEF WINDOWS}
var
  Frequency: Int64;
{$ENDIF}
begin
  {$IFDEF WINDOWS}
  Frequency := 1;
  QueryPerformanceFrequency(Frequency);
  Result := (CDClock - AStart) * 1000 / Frequency;
  {$ELSE}
  Result := CDClock - AStart;
  {$ENDIF}
end;

// As perguntas que o SQLdb faz ao catálogo do banco
function IsInternal(const ASQL: String): Boolean;
const
  Marks: array[0..6] of String = ('pragma table_info', 'pragma index_', 'sqlite_master', 'pg_class',
    'pg_catalog', 'rdb$', 'information_schema');
var
  Mark, Text: String;
begin
  Text := LowerCase(TrimLeft(ASQL));
  if AnsiStartsStr('show ', Text) then
    Exit(True);
  for Mark in Marks do
    if Pos(Mark, Text) > 0 then
      Exit(True);
  Result := False;
end;

function ValuesOf(AParams: TParams): String;
var
  P: TParam;
  I: Integer;
  Text: String;
begin
  Result := '';
  if AParams = nil then
    Exit;
  for I := 0 to AParams.Count - 1 do
  begin
    P := AParams[I];
    if P.IsNull then
      Text := 'vazio'
    else if P.DataType in [ftBlob, ftBytes, ftVarBytes, ftGraphic] then
      Text := '(' + IntToStr(Length(P.AsBytes)) + ' bytes)'
    else if P.DataType in [ftString, ftFixedChar, ftMemo, ftWideString, ftFixedWideChar, ftWideMemo] then
    begin
      Text := UTF8Encode(P.AsUnicodeString);
      if Length(UTF8Decode(Text)) > MaxValue then
        Text := UTF8Encode(Copy(UTF8Decode(Text), 1, MaxValue)) + '...';
      Text := '''' + Text + '''';
    end
    else
      Text := P.AsString;
    if Result <> '' then
      Result := Result + ', ';
    Result := Result + P.Name + '=' + Text;
  end;
end;

{ TCDMonitorCommand }

function TCDMonitorCommand.Text: String;

  // Sem as quebras de linha e os espaços repetidos
  function OneLine(const AText: String): String;
  begin
    Result := DelSpace1(StringsReplace(AText, [#13, #10, #9], [' ', ' ', ' '], [rfReplaceAll]));
    Result := Trim(Result);
  end;

begin
  Result := FormatDateTime('hh:nn:ss.zzz', When) + '  ' + FormatFloat('0.0', Elapsed) + ' ms  ';
  if Rows = 1 then
    Result := Result + '1 registro  '
  else if Rows >= 0 then
    Result := Result + IntToStr(Rows) + ' registros  ';
  Result := Result + OneLine(SQL);
  if Values <> '' then
    Result := Result + '  [' + OneLine(Values) + ']';
  if Error <> '' then
    Result := Result + '  ERRO: ' + OneLine(Error);
end;

{ TCDTrace }

constructor TCDTrace.Create;
begin
  inherited Create;
  FCursors := TList.Create;
end;

destructor TCDTrace.Destroy;
var
  I: Integer;
begin
  for I := 0 to FCursors.Count - 1 do
    TItem(FCursors[I]).Free;
  FCursors.Free;
  inherited Destroy;
end;

function TCDTrace.Find(ACursor: TSQLCursor; ACreate: Boolean): TObject;
var
  I: Integer;
begin
  for I := FCursors.Count - 1 downto 0 do
    if TItem(FCursors[I]).Cursor = ACursor then
      Exit(TItem(FCursors[I]));
  Result := nil;
  if not ACreate then
    Exit;
  Result := TItem.Create;
  TItem(Result).Cursor := ACursor;
  FCursors.Add(Result);
end;

procedure TCDTrace.Finish(AItem: TObject);
var
  Item: TItem absolute AItem;
begin
  if not Item.Pending then
    Exit;
  Item.Pending := False;
  if Assigned(FOnCommand) then
    FOnCommand(Item.Command);
end;

procedure TCDTrace.Prepared(ACursor: TSQLCursor; const ASQL: String);
begin
  TItem(Find(ACursor, True)).Command.SQL := ASQL;
end;

procedure TCDTrace.Unprepared(ACursor: TSQLCursor);
var
  Item: TObject;
begin
  Item := Find(ACursor, False);
  if Item = nil then
    Exit;
  FCursors.Remove(Item);
  try
    Finish(Item);
  finally
    Item.Free;
  end;
end;

procedure TCDTrace.Executed(ACursor: TSQLCursor; AParams: TParams; const AStart: Int64;
  ARows: Int64; const AError: String);
var
  Item: TItem;
begin
  if not Assigned(FOnCommand) then
    Exit;
  Item := TItem(Find(ACursor, True));
  Finish(Item);
  Item.Command.Elapsed := CDElapsed(AStart);
  Item.Command.When := Now - Item.Command.Elapsed / MSecsPerDay;
  Item.Command.Kind := mkCommand;
  if IsInternal(Item.Command.SQL) then
    Item.Command.Kind := mkInternal;
  Item.Command.Values := ValuesOf(AParams);
  Item.Command.Rows := ARows;
  Item.Command.Error := AError;
  Item.Pending := True;
  if ACursor.FSelectable and (AError = '') then
    Item.Command.Rows := 0
  else
    Finish(Item);
end;

procedure TCDTrace.Fetched(ACursor: TSQLCursor; const AStart: Int64; AMore: Boolean;
  const AError: String);
var
  Item: TItem;
begin
  if not Assigned(FOnCommand) then
    Exit;
  Item := TItem(Find(ACursor, False));
  if (Item = nil) or not Item.Pending then
    Exit;
  Item.Command.Elapsed := Item.Command.Elapsed + CDElapsed(AStart);
  Item.Command.Error := AError;
  if AMore then
    Inc(Item.Command.Rows)
  else
    Finish(Item);
end;

procedure TCDTrace.Add(AKind: TCDMonitorKind; const ASQL: String; const AStart: Int64;
  const AError: String);
var
  Command: TCDMonitorCommand;
begin
  if not Assigned(FOnCommand) then
    Exit;
  Command.Kind := AKind;
  Command.SQL := ASQL;
  Command.Values := '';
  Command.Rows := -1;
  Command.Elapsed := CDElapsed(AStart);
  Command.Error := AError;
  Command.When := Now - Command.Elapsed / MSecsPerDay;
  FOnCommand(Command);
end;

end.
