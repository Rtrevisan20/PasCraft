unit PasCraftDebuggerMain;

{$mode objfpc}{$H+}

interface

procedure RunDebugger;

implementation

uses
  {$IFDEF WINDOWS}Windows,{$ELSE}BaseUnix, Syscall, TermIO, LConvEncoding,{$ENDIF}
  Classes, SysUtils, Math, SyncObjs, LazUTF8, fpjson, jsonparser,
  DbgIntfBaseTypes, FpDbgController, FpDbgClasses, FpDbgCommon, FpDbgInfo, FpDbgUtil,
  FpdMemoryTools, FpPascalParser, FpPascalBuilder, FpErrorMessages,
  FpDbgDwarfDataClasses,
  FpDbgDwarfFreePascal; // ensina ao FpDebug as classes, textos e vetores do FPC

const
  MaxFrames = 100;
  MaxValue = 4000;
  MaxItems = 200; // os itens de um vetor que a árvore mostra
  // Uma linha sem código passa o ponto de parada para uma próxima, se estiver perto
  MaxBreakDistance = 10;
  // Em ponteiros, no FPC: o nome e a classe de cima na VMT, e a mensagem na classe Exception
  VmtClassName = 3;
  VmtParent = 2;
  ExceptionMessageField = 1;

type
  TMemReader = class(TDbgMemReader)
  protected
    function GetDbgProcess: TDbgProcess; override;
  end;

  { Um ponto de parada pedido pela IDE }
  TLineBreak = class
    FileName: String;
    Line: Integer;
    Point: TFpDbgBreakpoint; // nil: não há código nessa linha
  end;

  TInputThread = class(TThread)
  private
    FInput: THandle;
  protected
    procedure Execute; override;
  end;

  TDebugger = class
  private
    FController: TDbgController;
    FMemReader: TMemReader;
    FMemModel: TFpDbgMemModel;
    FMemConvertor: TFpDbgMemConvertorLittleEndian;
    FMemManager: TFpDbgMemManager;
    FBreaks: TList;
    FRaise: TFpDbgBreakpoint;
    FRunTo: TFpDbgBreakpoint;
    FExceptions: Boolean;
    FReason, FText: String;
    FExited: Boolean;
    FPauseWanted: Boolean;
    FStep: String; // o passo em andamento
    FStepBase: TDBGPtr;
    FFalseBreak: Boolean;
    FPausedAt: TDBGPtr; // onde foi a última parada que a IDE viu
    FLoaded: Boolean; // o Windows já avisou que carregou um programa de 32 bits
    function PointerSize: Integer;
    function FindClassName(AObject: TDBGPtr): String;
    function IsSilent(AObject: TDBGPtr): Boolean;
    function ReadText(AAddress: TDBGPtr): String;
    procedure CreateProcess(var AContinue: Boolean);
    procedure HitBreak(var AContinue: Boolean; const ABreak: TFpDbgBreakpoint;
      AEvent: TFPDEvent; AMore: Boolean);
    procedure HitException(var AContinue: Boolean; const AClass, AMessage: String);
    procedure ProcessExit(ACode: DWord);
    function AddLineBreak(const AFile: String; ALine: Integer): TFpDbgBreakpoint;
    procedure ApplyBreaks(AList: TJSONArray);
    procedure ReportBreaks;
    procedure ApplyWaiting;
    function PrintValue(AValue: TFpValue; AScope: TFpDbgSymbolScope): String;
    function InterfaceObject(AInterface: TDBGPtr): TDBGPtr;
    function Describe(AValue: TFpValue; AScope: TFpDbgSymbolScope; const AName, APath: String;
      ABrief: Boolean): TJSONObject;
    function Locals(AFrame: Integer): TJSONArray;
    procedure AddItems(AValue: TFpValue; AScope: TFpDbgSymbolScope; const APath: String;
      AList: TJSONArray);
    procedure AddFields(AValue: TFpValue; AScope: TFpDbgSymbolScope; const APath, AOwner: String;
      AList: TJSONArray);
    function Members(const APath, ADeclared, AOwner: String; AFrame: Integer): TJSONArray;
    procedure WaitForNames;
    function EvaluateOnce(const AExpression: String; AFrame: Integer; out AOk: Boolean): String;
    function Evaluate(const AExpression: String; AFrame: Integer; out AOk: Boolean): String;
    procedure ReportPause;
    procedure RepeatStep;
    procedure RunUntilPause;
    procedure Start(ACommand: TJSONObject);
    { Os comandos que valem com o programa rodando ou parado }
    function HandleSetting(ACommand: TJSONObject): Boolean;
    function Handle(ACommand: TJSONObject): Boolean;
  public
    constructor Create;
    destructor Destroy; override;
    procedure Run;
  end;

var
  Output: THandleStream;
  Commands: TThreadList;
  Arrived: TEvent;
  Debugger: TDebugger;
  Running: LongBool; // o programa está solto, e a thread principal, presa nele

procedure Send(AData: TJSONObject);
var
  Line: String;
begin
  try
    Line := AData.AsJSON + #10;
    Output.WriteBuffer(Line[1], Length(Line));
  finally
    AData.Free;
  end;
end;

{$IFNDEF WINDOWS}
{ O programa foi compilado no Windows, e os nomes dos arquivos são os de lá }
function WinCPToUTF8(const AText: String): String;
begin
  Result := CP1252ToUTF8(AText);
end;

function UTF8ToWinCP(const AText: String): String;
begin
  Result := UTF8ToCP1252(AText);
end;

{ A IDE abre outro processo igual a este, com --terminal, em uma janela de console. Ele escreve neste
  arquivo qual é o terminal dele, e espera o programa acabar. }
function TerminalFile(const AId: String): String;
begin
  Result := GetUserDir + '.pascraft-terminal-' + AId;
end;

procedure ExitProcess(ACode: Integer);
begin
  if ParamStr(1) = '--console' then
    SysUtils.DeleteFile(TerminalFile(ParamStr(2)));
  // No Linux, o programa depurado não acaba junto com o depurador
  if (Debugger <> nil) and (Debugger.FController.CurrentProcess <> nil) then
    fpKill(Debugger.FController.CurrentProcess.ProcessID, SIGKILL);
  fpExit(ACode);
end;
{$ENDIF}

{ O FPC grava os nomes dos arquivos na página de código do Windows }
function AsUTF8(const AText: String): String;
begin
  Result := AText;
  if FindInvalidUTF8Codepoint(PChar(AText), Length(AText)) >= 0 then
    Result := WinCPToUTF8(AText);
end;

function NextCommand: TJSONObject;
begin
  Result := nil;
  with Commands.LockList do
  try
    if Count > 0 then
    begin
      Result := TJSONObject(Items[0]);
      Delete(0);
    end;
  finally
    Commands.UnlockList;
  end;
end;

{ TMemReader }

function TMemReader.GetDbgProcess: TDbgProcess;
begin
  Result := Debugger.FController.CurrentProcess;
end;

{ TInputThread }

procedure TInputThread.Execute;
var
  Input: THandleStream;
  Buffer: array[0..8191] of Char;
  Pending, Chunk, Line: String;
  Count, P: Integer;
  Data: TJSONData;
begin
  Input := THandleStream.Create(FInput);
  Pending := '';
  repeat
    Count := Input.Read(Buffer, SizeOf(Buffer));
    if Count <= 0 then
      Break;
    SetString(Chunk, PChar(@Buffer[0]), Count);
    Pending := Pending + Chunk;
    P := Pos(#10, Pending);
    while P > 0 do
    begin
      Line := Trim(Copy(Pending, 1, P - 1));
      System.Delete(Pending, 1, P);
      P := Pos(#10, Pending);
      if Line = '' then
        Continue;
      Data := nil;
      try
        Data := GetJSON(Line);
      except
        // Uma linha inválida não pode encerrar o programa de quem está depurando
      end;
      if not (Data is TJSONObject) then
      begin
        Data.Free;
        Continue;
      end;
      Commands.Add(Data);
      Arrived.SetEvent;
      // Com o programa solto, a principal só atende depois de uma pausa
      if Running then
        Debugger.FController.Pause;
    end;
  until False;
  // A IDE fechou. O Windows encerra o programa junto com o depurador.
  ExitProcess(0);
end;

{ TDebugger }

constructor TDebugger.Create;
begin
  inherited Create;
  FBreaks := TList.Create;
  FExceptions := True;
  FMemReader := TMemReader.Create;
  FMemModel := TFpDbgMemModel.Create;
  FMemConvertor := TFpDbgMemConvertorLittleEndian.Create;
  FMemManager := TFpDbgMemManager.Create(FMemReader, FMemConvertor, FMemModel);
  FController := TDbgController.Create(FMemManager, FMemModel);
  FController.OnCreateProcessEvent := @CreateProcess;
  FController.OnHitBreakpointEvent := @HitBreak;
  FController.OnExceptionEvent := @HitException;
  FController.OnProcessExitEvent := @ProcessExit;
  // O console, se houver, é o deste processo: assim ele continua aberto no fim
  FController.ForceNewConsoleWin := False;
  FController.NextOnlyStopOnStartLine := True;
end;

destructor TDebugger.Destroy;
begin
  FController.Free;
  FMemManager.Free;
  FMemConvertor.Free;
  FMemModel.Free;
  FMemReader.Free;
  FBreaks.Free;
  inherited Destroy;
end;

function TDebugger.ReadText(AAddress: TDBGPtr): String;
var
  Address: TDBGPtr;
  Size: Int64;
begin
  Result := '';
  // Uma AnsiString é um ponteiro, com o tamanho logo antes do texto
  if not FController.CurrentProcess.ReadAddress(AAddress, Address) or (Address = 0) then
    Exit;
  if not FController.CurrentProcess.ReadData(Address - 8, 8, Size) or (Size <= 0) then
    Exit;
  if Size > MaxValue then
    Size := MaxValue;
  SetLength(Result, Size);
  if not FController.CurrentProcess.ReadData(Address, Size, Result[1]) then
    Result := '';
end;

{ O tamanho de um ponteiro no programa depurado, que pode ser de 32 bits }
function TDebugger.PointerSize: Integer;
begin
  if FController.CurrentProcess.Mode = dm32 then
    Result := 4
  else
    Result := 8;
end;

function TDebugger.FindClassName(AObject: TDBGPtr): String;
var
  Vmt, Address: TDBGPtr;
  Text: ShortString;
begin
  Result := '';
  with FController.CurrentProcess do
    if ReadAddress(AObject, Vmt) and ReadAddress(Vmt + VmtClassName * PointerSize, Address)
      and ReadData(Address, 1, Text[0]) and ReadData(Address + 1, Length(Text), Text[1]) then
      Result := Text;
end;

{ EAbort existe para não incomodar ninguém }
function TDebugger.IsSilent(AObject: TDBGPtr): Boolean;
var
  Vmt, Address, Parent: TDBGPtr;
  Text: ShortString;
  Depth: Integer;
begin
  Result := False;
  if not FController.CurrentProcess.ReadAddress(AObject, Vmt) then
    Exit;
  for Depth := 0 to 20 do
    with FController.CurrentProcess do
    begin
      if (Vmt = 0) or not ReadAddress(Vmt + VmtClassName * PointerSize, Address)
        or not ReadData(Address, 1, Text[0]) or not ReadData(Address + 1, Length(Text), Text[1]) then
        Exit;
      if SameText(Text, 'EAbort') then
        Exit(True);
      // vParentRef: o endereço de onde está o endereço da VMT de cima
      if not ReadAddress(Vmt + VmtParent * PointerSize, Parent) or (Parent = 0)
        or not ReadAddress(Parent, Vmt) then
        Exit;
    end;
end;

procedure TDebugger.CreateProcess(var AContinue: Boolean);
begin
  FRaise := FController.CurrentProcess.AddBreak('FPC_RAISEEXCEPTION');
  AContinue := False;
  FReason := 'created';
end;

{$IFNDEF WINDOWS}
const
  TRAP_BRKPT = 1;
  SI_KERNEL = $80; // o que o int3 dá nos x86

{ Depois de cada instrução, o FpDebug acredita em um ponto de parada se o byte anterior for CC, mas ele
  pode ser só o fim dela, como em lea eax, [ebp-$34]. O mesmo vale para o sinal com que o pausamos. O
  Linux sabe por que o programa parou. }
function StopCode(AThread: Integer): LongInt;
const
  PTRACE_GETSIGINFO = $4202;
var
  Info: array[0..63] of LongInt; // sinal, erro, motivo...
begin
  FillChar(Info, SizeOf(Info), 0);
  if Do_SysCall(syscall_nr_ptrace, PTRACE_GETSIGINFO, AThread, 0, TSysParam(@Info)) = 0 then
    Result := Info[2]
  else
    Result := SI_KERNEL;
end;

function IsRealBreak(AThread: Integer): Boolean;
begin
  Result := StopCode(AThread) in [TRAP_BRKPT, SI_KERNEL];
end;
{$ENDIF}

procedure TDebugger.HitBreak(var AContinue: Boolean; const ABreak: TFpDbgBreakpoint;
  AEvent: TFPDEvent; AMore: Boolean);
var
  I: Integer;
  Instance: TDBGPtr;
begin
  {$IFNDEF WINDOWS}
  // Zero ou menos: um sinal nosso, que pode chegar depois de o programa já ter parado. Ele é entregue
  // ao continuar, antes de qualquer instrução, e a mesma parada não pode aparecer de novo
  if (StopCode(FController.CurrentThread.ID) <= 0) and ((ABreak = nil)
    or (FController.CurrentThread.GetInstructionPointerRegisterValue = FPausedAt)) then
  begin
    FFalseBreak := True;
    AContinue := False;
    Exit;
  end;
  {$ENDIF}
  if ABreak <> nil then
  begin
    if ABreak = FRaise then
    begin
      // O objeto vem em RCX, no Linux em RDI ou, em 32 bits, em EAX
      if PointerSize = 4 then
        I := 0
      else
        I := {$IFDEF WINDOWS}2{$ELSE}5{$ENDIF};
      Instance := FController.CurrentThread.RegisterValueList.FindRegisterByDwarfIndex(I).NumValue;
      if FExceptions and not IsSilent(Instance) then
      begin
        FReason := 'exception';
        FText := FindClassName(Instance) + ': ' + ReadText(Instance + ExceptionMessageField * PointerSize);
      end;
    end
    else
    begin
      if ABreak = FRunTo then
        FReason := 'step';
      for I := 0 to FBreaks.Count - 1 do
        if TLineBreak(FBreaks[I]).Point = ABreak then
          FReason := 'break';
    end;
  end
  else if AEvent = deFinishedStep then
  begin
    if FReason = '' then
      FReason := 'step';
  end
  {$IFNDEF WINDOWS}
  else if (AEvent = deHardCodedBreakpoint) and not IsRealBreak(FController.CurrentThread.ID) then
  begin
    if FReason = '' then
      if (FStep <> '') and FController.CurrentThread.IsAtStartOfLine
        and (FController.CurrentThread.CompareStepInfo = dcsiNewLine) then
        FReason := 'step'
      else
        FFalseBreak := True;
  end
  {$ENDIF}
  else if AEvent = deHardCodedBreakpoint then
  begin
    // Em um programa de 32 bits, a primeira parada é do Windows, antes do código dele
    if {$IFDEF WINDOWS}(PointerSize = 8) or FLoaded{$ELSE}True{$ENDIF} then
    begin
      if FReason = '' then
        FReason := 'break';
    end;
    FLoaded := True;
  end;
  // Sem motivo, foi uma pausa para atender a IDE: RunUntilPause decide
  AContinue := False;
end;

procedure TDebugger.HitException(var AContinue: Boolean; const AClass, AMessage: String);
begin
  AContinue := not FExceptions;
  if AContinue then
    Exit;
  FReason := 'exception';
  FText := AClass;
  if AMessage <> '' then
    FText := FText + ': ' + AMessage;
end;

procedure TDebugger.ProcessExit(ACode: DWord);
begin
  FExited := True;
  Send(TJSONObject.Create(['event', 'exited', 'code', Int64(LongInt(ACode))]));
end;

function TDebugger.AddLineBreak(const AFile: String; ALine: Integer): TFpDbgBreakpoint;
var
  Addresses: TDBGPtrArray;
begin
  Result := nil;
  Addresses := nil;
  with FController.CurrentProcess do
  begin
    // O nome completo diferencia arquivos iguais em pastas diferentes, mas o FPC nem sempre o grava
    if not DbgInfo.HasInfo then
      Exit;
    GetLineAddresses(AFile, ALine, Addresses, nil, fsNext, MaxBreakDistance);
    if Length(Addresses) = 0 then
      GetLineAddresses(UTF8ToWinCP(AFile), ALine, Addresses, nil, fsNext, MaxBreakDistance);
    if Length(Addresses) = 0 then
      GetLineAddresses(UTF8ToWinCP(ExtractFileName(AFile)), ALine, Addresses, nil, fsNext,
        MaxBreakDistance);
    if Length(Addresses) > 0 then
      Result := AddBreak(Addresses);
  end;
end;

procedure TDebugger.ApplyBreaks(AList: TJSONArray);
var
  I, J: Integer;
  Item: TJSONObject;
  Old: TList;
  Found: TLineBreak;
begin
  // Os que não mudaram ficam como estão: o programa pode estar parado em um deles
  Old := FBreaks;
  FBreaks := TList.Create;
  for I := 0 to AList.Count - 1 do
  begin
    Item := AList.Objects[I];
    Found := nil;
    for J := 0 to Old.Count - 1 do
      with TLineBreak(Old[J]) do
        if SameText(FileName, Item.Get('file', '')) and (Line = Item.Get('line', 0)) then
        begin
          Found := TLineBreak(Old[J]);
          Old.Delete(J);
          Break;
        end;
    if Found = nil then
    begin
      Found := TLineBreak.Create;
      Found.FileName := Item.Get('file', '');
      Found.Line := Item.Get('line', 0);
      Found.Point := AddLineBreak(Found.FileName, Found.Line);
    end;
    FBreaks.Add(Found);
  end;
  for J := 0 to Old.Count - 1 do
  begin
    TLineBreak(Old[J]).Point.Free;
    TLineBreak(Old[J]).Free;
  end;
  Old.Free;
  ReportBreaks;
end;

procedure TDebugger.ReportBreaks;
var
  List: TJSONArray;
  I: Integer;
begin
  List := TJSONArray.Create;
  for I := 0 to FBreaks.Count - 1 do
    with TLineBreak(FBreaks[I]) do
      List.Add(TJSONObject.Create(['file', FileName, 'line', Line, 'valid', Point <> nil]));
  Send(TJSONObject.Create(['event', 'breaks', 'breaks', List]));
end;

function TDebugger.PrintValue(AValue: TFpValue; AScope: TFpDbgSymbolScope): String;
var
  Printer: TFpPascalPrettyPrinter;
  P, I: Integer;
begin
  Printer := TFpPascalPrettyPrinter.Create(SizeOf(Pointer));
  try
    Printer.AddressSize := AScope.SizeOfAddress;
    Printer.Context := AScope.LocationContext;
    if not Printer.PrintValue(Result, AValue) then
      Result := '?';
  finally
    Printer.Free;
  end;
  Result := StringReplace(StringReplace(Result, #13, '', [rfReplaceAll]), #10, ' ', [rfReplaceAll]);
  // Detalhes internos: o endereço antes de um texto e o ponteiro da classe
  P := Pos('^: ', Result);
  if (Result <> '') and (Result[1] = '$') and (P > 0) and (P < 24) then
    Delete(Result, 1, P + 2);
  P := Pos('(_vptr$', Result);
  if P > 0 then
  begin
    I := Pos('; ', Result);
    if I > P then
      Delete(Result, P + 1, I + 1 - P);
  end;
  if Length(Result) > MaxValue then
    Result := UTF8Copy(Result, 1, MaxValue div 2) + '...';
end;

{ O objeto por trás de uma interface. A primeira rotina da tabela dela só acerta o endereço, e o
  valor que ela desconta é a distância até o começo do objeto }
function TDebugger.InterfaceObject(AInterface: TDBGPtr): TDBGPtr;
var
  Table, Code: TDBGPtr;
  Bytes: array[0..7] of Byte;
  Distance: LongInt;
begin
  Result := 0;
  with FController.CurrentProcess do
    if not ReadAddress(AInterface, Table) or not ReadAddress(Table, Code)
      or not ReadData(Code, SizeOf(Bytes), Bytes) then
      Exit;
  Distance := 0;
  if PointerSize = 4 then
  begin
    // sub dword [esp+4], N
    if (Bytes[1] <> $6C) or (Bytes[2] <> $24) or (Bytes[3] <> $04) then
      Exit;
    if Bytes[0] = $83 then
      Distance := ShortInt(Bytes[4])
    else if Bytes[0] = $81 then
      Move(Bytes[4], Distance, 4);
  end
  // sub rcx, N
  else if (Bytes[0] = $48) and (Bytes[1] = $83) and (Bytes[2] = $E9) then
    Distance := ShortInt(Bytes[3])
  else if (Bytes[0] = $48) and (Bytes[1] = $81) and (Bytes[2] = $E9) then
    Move(Bytes[3], Distance, 4);
  if (Distance > 0) and IsValidIdent(FindClassName(AInterface - Distance)) then
    Result := AInterface - Distance;
end;

{ Uma linha da árvore. "path": a expressão que chega nela; "open": tem o que abrir. ABrief: de um
  objeto, só a classe e o endereço }
function TDebugger.Describe(AValue: TFpValue; AScope: TFpDbgSymbolScope;
  const AName, APath: String; ABrief: Boolean): TJSONObject;
var
  Text, Path, ClassText: String;
  Address, Instance: TDBGPtr;
  Open: Boolean;
  Pointed: TFpSymbol;
begin
  Path := APath;
  Open := False;
  Result := TJSONObject.Create(['name', AName]);
  try
    if AValue.TypeInfo <> nil then
      Result.Add('type', AValue.TypeInfo.Name);
    case AValue.Kind of
      skClass, skInterface:
        begin
          Address := AValue.AsCardinal;
          Instance := Address;
          if AValue.Kind = skInterface then
            Instance := InterfaceObject(Address);
          ClassText := '';
          if Instance <> 0 then
            ClassText := FindClassName(Instance);
          if Address = 0 then
            Text := 'nil'
          else if IsValidIdent(ClassText) then
          begin
            Text := Format('%s($%x)', [ClassText, Instance]);
            Open := True;
            // A classe de verdade tem mais campos que a declarada
            if (AValue.Kind = skInterface) or (AValue.TypeInfo = nil)
              or not SameText(ClassText, AValue.TypeInfo.Name) then
              Path := Format('%s($%x)', [ClassText, Instance])
            else if not ABrief then
              Text := PrintValue(AValue, AScope);
          end
          else
            Text := Format('$%x', [Address]);
        end;
      skRecord, skObject, skArray:
        begin
          Text := PrintValue(AValue, AScope);
          Open := AValue.MemberCount > 0;
        end;
      skPointer:
        begin
          if AValue.AsCardinal = 0 then
            Text := 'nil'
          else
            Text := PrintValue(AValue, AScope);
          Pointed := AValue.TypeInfo;
          if Pointed <> nil then
            Pointed := Pointed.TypeInfo;
          Open := (AValue.AsCardinal <> 0) and (Pointed <> nil) and (Pointed.Kind in [skRecord, skObject]);
          if Open then
            Path := APath + '^';
        end;
    else
      Text := PrintValue(AValue, AScope);
    end;
  except
    on E: Exception do
      Text := '? (' + E.Message + ')';
  end;
  Result.Add('value', Text);
  Result.Add('path', Path);
  if Path <> APath then
    Result.Add('declared', APath);
  Result.Add('open', Open);
end;

function TDebugger.Locals(AFrame: Integer): TJSONArray;
var
  Scope: TFpDbgSymbolScope;
  Routine, Value: TFpValue;
  I: Integer;
  Text: String;
  Names: TStringList;
begin
  Result := TJSONArray.Create;
  Scope := FController.CurrentProcess.FindSymbolScope(FController.CurrentThread.ID, AFrame);
  if Scope = nil then
    Exit;
  Routine := nil;
  Names := TStringList.Create;
  try
    if Scope.SymbolAtAddress <> nil then
      Routine := Scope.ProcedureAtAddress;
    if Routine = nil then
      Exit;
    for I := 0 to Routine.MemberCount - 1 do
    begin
      Value := Routine.Member[I];
      if Value = nil then
        Continue;
      try
        if (Value.DbgSymbol = nil) or (Value.DbgSymbol.Name = '') then
          Continue;
        // O resultado de uma função vem três vezes: result, RESULT e com o nome dela
        if (Names.IndexOf(Value.DbgSymbol.Name) >= 0) or (Value.DbgSymbol.Name[1] = '$')
          or SameText(Value.DbgSymbol.Name, Scope.SymbolAtAddress.Name) then
          Continue;
        Names.Add(Value.DbgSymbol.Name);
        Text := Value.DbgSymbol.Name;
        if SameText(Text, 'result') then
          Text := 'Result'
        else if Text = 'self' then
          Text := 'Self';
        Result.Add(Describe(Value, Scope, Text, Text, False));
      finally
        Value.ReleaseReference;
      end;
    end;
  finally
    Names.Free;
    Routine.ReleaseReference;
    Scope.ReleaseReference;
  end;
end;

{ Os campos que uma classe declara e, em uma linha só, a classe de cima: um formulário herda
  centenas de campos, e os que interessam são os dele. AOwner: de qual das classes; vazio é a última }
procedure TDebugger.AddFields(AValue: TFpValue; AScope: TFpDbgSymbolScope;
  const APath, AOwner: String; AList: TJSONArray);
var
  I, First: Integer;
  Field: TFpValue;
  Owner, Above, Name: String;
  Owners, Names: TStringList;

  { De qual classe é o campo. Falso para uma rotina, que não tem valor }
  function OwnerOf(AField: TFpValue; out AOwnerName: String): Boolean;
  begin
    Result := (AField <> nil) and (AField.DbgSymbol <> nil)
      and not (AField.Kind in [skProcedure, skFunction, skNone])
      and (Pos('$', AField.DbgSymbol.Name) = 0);
    AOwnerName := '';
    if Result and (AField.ParentTypeInfo <> nil) then
      AOwnerName := AField.ParentTypeInfo.Name;
  end;

begin
  Owners := TStringList.Create;
  Names := TStringList.Create;
  try
    // As classes de cima vêm antes
    for I := 0 to AValue.MemberCount - 1 do
    begin
      Field := AValue.Member[I];
      try
        if OwnerOf(Field, Name) then
        begin
          if Owners.IndexOf(Name) < 0 then
            Owners.Add(Name);
          Names.Add(Field.DbgSymbol.Name);
        end;
      finally
        Field.ReleaseReference;
      end;
    end;
    if Owners.Count = 0 then
      Exit;
    First := Owners.IndexOf(AOwner);
    if First < 0 then
      First := Owners.Count - 1;
    Owner := Owners[First];
    if First > 0 then
    begin
      Above := Owners[First - 1];
      AList.Add(TJSONObject.Create(['name', Above, 'type', '', 'value', '', 'path', APath, 'owner', Above,
        'open', True]));
    end;
    for I := 0 to AValue.MemberCount - 1 do
    begin
      Field := AValue.Member[I];
      try
        // Uma propriedade que só lê o campo dela não precisa de outra linha
        if OwnerOf(Field, Name) and (Name = Owner) and (Names.IndexOf('F' + Field.DbgSymbol.Name) < 0) then
          AList.Add(Describe(Field, AScope, Field.DbgSymbol.Name, APath + '.' + Field.DbgSymbol.Name, True));
      finally
        Field.ReleaseReference;
      end;
    end;
  finally
    Names.Free;
    Owners.Free;
  end;
end;

procedure TDebugger.AddItems(AValue: TFpValue; AScope: TFpDbgSymbolScope; const APath: String;
  AList: TJSONArray);
var
  I: Integer;
  Low: Int64;
  Item: TFpValue;
  Name: String;
begin
  Low := 0;
  if AValue.HasBounds then
    Low := AValue.OrdLowBound;
  for I := 0 to Min(AValue.MemberCount, MaxItems) - 1 do
  begin
    Item := AValue.Member[Low + I];
    if Item = nil then
      Continue;
    try
      Name := Format('[%d]', [Low + I]);
      AList.Add(Describe(Item, AScope, Name, APath + Name, True));
    finally
      Item.ReleaseReference;
    end;
  end;
  if AValue.MemberCount > MaxItems then
    AList.Add(TJSONObject.Create(['name', '...', 'type', '', 'path', '', 'open', False, 'value',
      Format('mais %d itens', [AValue.MemberCount - MaxItems])]));
end;

{ O que há dentro de um objeto, registro ou vetor }
function TDebugger.Members(const APath, ADeclared, AOwner: String; AFrame: Integer): TJSONArray;
var
  Scope: TFpDbgSymbolScope;
  Expression: TFpPascalExpression;
  Value: TFpValue;
  Path: String;
begin
  Result := TJSONArray.Create;
  WaitForNames;
  Scope := FController.CurrentProcess.FindSymbolScope(FController.CurrentThread.ID, AFrame);
  if Scope = nil then
    Exit;
  Expression := nil;
  try
    try
      Expression := TFpPascalExpression.Create(APath, Scope);
      Value := Expression.ResultValue;
      Path := APath;
      // A classe de verdade pode estar em uma unit sem informação de depuração
      if (not Expression.Valid or (Value = nil)) and (ADeclared <> '') then
      begin
        Expression.Free;
        Expression := nil;
        Path := ADeclared;
        Expression := TFpPascalExpression.Create(Path, Scope);
        Value := Expression.ResultValue;
      end;
      if not Expression.Valid or (Value = nil) then
        Exit;
      if Value.Kind = skArray then
        AddItems(Value, Scope, Path, Result)
      else
        AddFields(Value, Scope, Path, AOwner, Result);
    except
      // O que já foi lido vale, e a IDE sempre recebe uma resposta
      on Exception do;
    end;
  finally
    Expression.Free;
    Scope.ReleaseReference;
  end;
end;

function TDebugger.EvaluateOnce(const AExpression: String; AFrame: Integer; out AOk: Boolean): String;
var
  Scope: TFpDbgSymbolScope;
  Expression: TFpPascalExpression;
  Item: TJSONObject;
begin
  AOk := False;
  Result := 'Sem informação de depuração aqui.';
  Scope := FController.CurrentProcess.FindSymbolScope(FController.CurrentThread.ID, AFrame);
  if Scope = nil then
    Exit;
  Expression := nil;
  try
    try
      Expression := TFpPascalExpression.Create(AExpression, Scope);
      Expression.ResultValue; // faz a avaliação completa
      AOk := Expression.Valid and (Expression.ResultValue <> nil);
      if AOk then
      begin
        Item := Describe(Expression.ResultValue, Scope, '', AExpression, False);
        Result := Item.Get('value', '');
        Item.Free;
      end
      else
        Result := ErrorHandler.ErrorAsString(Expression.Error);
    except
      on E: Exception do
      begin
        AOk := False;
        Result := E.Message;
      end;
    end;
  finally
    Expression.Free;
    Scope.ReleaseReference;
  end;
end;

{ O FpDebug prepara os nomes em outras threads, e a busca por uma variável local não espera por
  elas: logo depois de abrir o programa, um nome que existe poderia não ser encontrado }
procedure TDebugger.WaitForNames;
var
  Info: TDbgInfo;
  I: Integer;
begin
  Info := FController.CurrentProcess.DbgInfo;
  if Info is TFpDwarfInfo then
    for I := 0 to TFpDwarfInfo(Info).CompilationUnitsCount - 1 do
      TFpDwarfInfo(Info).CompilationUnits[I].WaitForComputeHashes;
end;

{ Uma propriedade com função de leitura não está na informação de depuração, mas o campo dela,
  por convenção, tem o mesmo nome com F: Button1.Caption é Button1.FCaption }
function TDebugger.Evaluate(const AExpression: String; AFrame: Integer; out AOk: Boolean): String;
var
  P: Integer;
  Field: String;
begin
  WaitForNames;
  Result := EvaluateOnce(AExpression, AFrame, AOk);
  if AOk then
    Exit;
  P := AExpression.LastIndexOf('.') + 1;
  Field := Copy(AExpression, P + 1, MaxInt);
  if IsValidIdent(Field) then
  begin
    Field := EvaluateOnce(Copy(AExpression, 1, P) + 'F' + Field, AFrame, AOk);
    if AOk then
      Exit(Field);
  end;
  if Pos('not found', Result) > 0 then
    Result := 'Não encontrado aqui.';
end;

procedure TDebugger.ReportPause;
var
  Stack: TJSONArray;
  I, Selected: Integer;
begin
  Stack := TJSONArray.Create;
  Selected := -1;
  with FController.CurrentThread do
  begin
    PrepareCallStackEntryList(MaxFrames);
    for I := 0 to CallStackEntryList.Count - 1 do
    begin
      if I >= MaxFrames then
        Break;
      with CallStackEntryList[I] do
      begin
        if (Selected < 0) and (SourceFile <> '') and (Line > 0) then
          Selected := I;
        Stack.Add(TJSONObject.Create(['name', FunctionName, 'file', AsUTF8(SourceFile), 'line', Max(0, Line)]));
      end;
    end;
  end;
  if Selected < 0 then
    Selected := 0;
  Send(TJSONObject.Create(['event', 'paused', 'reason', FReason, 'text', FText, 'stack', Stack,
    'frame', Selected, 'locals', Locals(Selected)]));
end;

{ Os comandos que chegaram com o programa solto e não precisam que ele fique parado }
procedure TDebugger.ApplyWaiting;
var
  Command: TJSONObject;
begin
  Command := NextCommand;
  while Command <> nil do
  begin
    try
      if Command.Get('cmd', '') = 'pause' then
        FPauseWanted := True
      else
        HandleSetting(Command);
    finally
      Command.Free;
    end;
    Command := NextCommand;
  end;
end;

{ Segue com o passo que uma parada falsa interrompeu }
procedure TDebugger.RepeatStep;
begin
  case FStep of
    'over': FController.Next;
    'into': FController.Step;
    'out':
      if FController.CurrentThread.GetStackPointerRegisterValue > FStepBase then
        FController.Next // já saiu da rotina
      else
        FController.StepOut;
  else
    FController.ContinueRun;
  end;
end;

procedure TDebugger.RunUntilPause;
var
  Continue: Boolean;
begin
  Send(TJSONObject.Create(['event', 'running']));
  FPauseWanted := False;
  Running := True;
  // Um comando pode ter chegado um instante antes de Running
  with Commands.LockList do
  try
    if Count > 0 then
      FController.Pause;
  finally
    Commands.UnlockList;
  end;
  repeat
    FReason := '';
    FText := '';
    FFalseBreak := False;
    repeat
      FController.ProcessLoop;
      FController.SendEvents(Continue);
    until not Continue or FExited;
    if FExited then
      Break;
    ApplyWaiting;
    if (FReason = '') and FPauseWanted then
    begin
      FReason := 'pause';
      // O Windows pausa em uma thread que ele cria: a que interessa é a do programa
      FController.CurrentThreadId := FController.MainProcess.MainThread.ID;
    end;
    if FReason = '' then
      if FFalseBreak then
        RepeatStep
      else
        FController.ContinueRun;
  until FReason <> '';
  FStep := '';
  Running := False;
  FreeAndNil(FRunTo);
  if not FExited then
  begin
    FPausedAt := FController.CurrentThread.GetInstructionPointerRegisterValue;
    ReportPause;
  end;
end;

procedure TDebugger.Start(ACommand: TJSONObject);
var
  Continue: Boolean;
begin
  // Pelo SSH, eles partem da pasta da pessoa
  FController.ExecutableFilename := ExpandFileName(ACommand.Get('exe', ''));
  FController.WorkingDirectory := ExpandFileName(ACommand.Get('dir', ''));
  FExceptions := ACommand.Get('exceptions', True);
  if not FController.Run then
  begin
    Send(TJSONObject.Create(['event', 'error', 'text', 'Não foi possível abrir o programa.']));
    FExited := True;
    Exit;
  end;
  repeat
    FController.ProcessLoop;
    FController.SendEvents(Continue);
  until (FReason = 'created') or FExited;
  if FExited then
    Exit;
  if not FController.CurrentProcess.DbgInfo.HasInfo then
    Send(TJSONObject.Create(['event', 'nodebuginfo']));
  ApplyBreaks(ACommand.Arrays['breaks']);
  FController.ContinueRun;
  RunUntilPause;
end;

function TDebugger.HandleSetting(ACommand: TJSONObject): Boolean;
begin
  Result := True;
  case ACommand.Get('cmd', '') of
    'breaks': ApplyBreaks(ACommand.Arrays['breaks']);
    'exceptions': FExceptions := ACommand.Get('on', True);
  else
    Result := False;
  end;
end;

{ Verdadeiro se o programa volta a rodar }
function TDebugger.Handle(ACommand: TJSONObject): Boolean;
var
  Ok: Boolean;
  Text: String;
begin
  Result := True;
  case ACommand.Get('cmd', '') of
    'over', 'into', 'out':
      begin
        FStep := ACommand.Get('cmd', '');
        FStepBase := FController.CurrentThread.GetStackBasePointerRegisterValue;
      end;
  end;
  case ACommand.Get('cmd', '') of
    'continue': FController.ContinueRun;
    'over': FController.Next;
    'into': FController.Step;
    'out': FController.StepOut;
    'runto':
      begin
        FRunTo := AddLineBreak(ACommand.Get('file', ''), ACommand.Get('line', 0));
        FController.ContinueRun;
      end;
    'frame':
      begin
        Send(TJSONObject.Create(['event', 'locals', 'frame', ACommand.Get('index', 0), 'locals',
          Locals(ACommand.Get('index', 0))]));
        Result := False;
      end;
    'members':
      begin
        Send(TJSONObject.Create(['event', 'members', 'path', ACommand.Get('path', ''), 'owner',
          ACommand.Get('owner', ''), 'members', Members(ACommand.Get('path', ''),
          ACommand.Get('declared', ''), ACommand.Get('owner', ''), ACommand.Get('frame', 0))]));
        Result := False;
      end;
    'eval':
      begin
        Text := Evaluate(ACommand.Get('text', ''), ACommand.Get('frame', 0), Ok);
        Send(TJSONObject.Create(['event', 'value', 'text', ACommand.Get('text', ''), 'value', Text,
          'ok', Ok]));
        Result := False;
      end;
  else
    HandleSetting(ACommand);
    Result := False;
  end;
end;

procedure TDebugger.Run;
var
  Command: TJSONObject;
begin
  repeat
    Command := NextCommand;
    if Command = nil then
    begin
      Arrived.WaitFor(INFINITE);
      Continue;
    end;
    try
      try
        if Command.Get('cmd', '') = 'start' then
          Start(Command)
        else if FController.CurrentProcess <> nil then
          if Handle(Command) then
            RunUntilPause;
      except
        on E: Exception do
          Send(TJSONObject.Create(['event', 'error', 'text', E.Message]));
      end;
    finally
      Command.Free;
    end;
  until FExited;
end;

{$IFDEF WINDOWS}
{ O programa de console usa o console deste processo, e não os canais com a IDE }
procedure UseConsole;
var
  Security: TSecurityAttributes;
  Handle: THandle;
begin
  Security.nLength := SizeOf(Security);
  Security.lpSecurityDescriptor := nil;
  Security.bInheritHandle := True;
  Handle := CreateFile('CONOUT$', GENERIC_READ or GENERIC_WRITE,
    FILE_SHARE_READ or FILE_SHARE_WRITE, @Security, OPEN_EXISTING, 0, 0);
  if Handle <> INVALID_HANDLE_VALUE then
  begin
    SetStdHandle(STD_OUTPUT_HANDLE, Handle);
    SetStdHandle(STD_ERROR_HANDLE, Handle);
  end;
  Handle := CreateFile('CONIN$', GENERIC_READ or GENERIC_WRITE,
    FILE_SHARE_READ or FILE_SHARE_WRITE, @Security, OPEN_EXISTING, 0, 0);
  if Handle <> INVALID_HANDLE_VALUE then
    SetStdHandle(STD_INPUT_HANDLE, Handle);
end;

{ Dá tempo de ler o que um programa de console escreveu }
procedure WaitForKey;
var
  Text: UnicodeString;
  Buffer: array[0..15] of WideChar;
  Count: DWORD;
begin
  Text := UTF8Decode(#13#10'O programa terminou. Pressione Enter para fechar.');
  WriteConsoleW(GetStdHandle(STD_OUTPUT_HANDLE), PWideChar(Text), Length(Text), @Count, nil);
  ReadConsoleW(GetStdHandle(STD_INPUT_HANDLE), @Buffer, Length(Buffer), @Count, nil);
end;
{$ELSE}
procedure UseConsole;
var
  Name: String;
  I: Integer;
begin
  for I := 1 to 200 do
  begin
    Name := TerminalFile(ParamStr(2));
    if FileExists(Name) then
    begin
      with TStringList.Create do
      try
        LoadFromFile(Name);
        if Count > 1 then // a segunda linha diz que ele acabou de escrever
        begin
          Debugger.FController.ConsoleTty := Strings[0];
          Exit;
        end;
      finally
        Free;
      end;
    end;
    Sleep(50);
  end;
end;

procedure WaitForKey;
begin
  // O terminal percebe que o arquivo sumiu
  SysUtils.DeleteFile(TerminalFile(ParamStr(2)));
end;

{ A janela foi fechada }
procedure HangUp(ASignal: cint); cdecl;
begin
  fpUnlink(TerminalFile(ParamStr(2)));
  fpExit(1);
end;

procedure RunTerminal;
var
  Name: String;
begin
  Name := TerminalFile(ParamStr(2));
  fpSignal(SIGHUP, @HangUp);
  with TStringList.Create do
  try
    Add(TTYName(0));
    Add('pronto');
    SaveToFile(Name);
  finally
    Free;
  end;
  while FileExists(Name) do
    Sleep(100);
  WriteLn;
  WriteLn('O programa terminou. Pressione Enter para fechar.');
  ReadLn;
end;

const
  STD_INPUT_HANDLE = 0;
  STD_OUTPUT_HANDLE = 1;

{ Uma cópia do canal com a IDE, que o programa depurado não recebe }
function GetStdHandle(AHandle: THandle): THandle;
var
  Null: cint;
begin
  Result := fpDup(AHandle);
  fpFcntl(Result, F_SETFD, 1); // FD_CLOEXEC
  if AHandle = STD_INPUT_HANDLE then
    Null := fpOpen('/dev/null', O_RDONLY)
  else
    Null := fpOpen('/dev/null', O_WRONLY);
  fpDup2(Null, AHandle);
  fpClose(Null);
end;
{$ENDIF}

procedure RunDebugger;
var
  Reader: TInputThread;
begin
  {$IFNDEF WINDOWS}
  AllowDirectorySeparators := ['/', '\'];
  if ParamStr(1) = '--terminal' then
  begin
    RunTerminal;
    Exit;
  end;
  {$ENDIF}
  Output := THandleStream.Create(GetStdHandle(STD_OUTPUT_HANDLE));
  Commands := TThreadList.Create;
  Arrived := TEvent.Create(nil, False, False, '');
  Debugger := TDebugger.Create;
  Reader := TInputThread.Create(True);
  Reader.FInput := GetStdHandle(STD_INPUT_HANDLE);
  if ParamStr(1) = '--console' then
    UseConsole; // depois de guardar os canais com a IDE
  Reader.Start;
  Debugger.Run;
  if ParamStr(1) = '--console' then
    WaitForKey;
  // A leitura fica presa na entrada até a IDE fechar: não dá para esperar por ela
  ExitProcess(0);
end;

end.
