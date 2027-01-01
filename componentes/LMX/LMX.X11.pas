unit LMX.X11;

{$mode objfpc}{$H+}
// Os números da conversa dão a volta, de propósito
{$R-}{$Q-}

{
  A conversa com o servidor gráfico do Linux, pelo protocolo X11, sem a libX11. Assim o programa
  não depende de nenhuma biblioteca instalada, em 32 ou 64 bits. Só tem os pedidos que o LMX usa.
  Serve para o Xorg e para o XWayland. Os números são os da especificação do protocolo:
  https://www.x.org/releases/current/doc/xproto/x11protocol.html
}

interface

uses
  Classes, SysUtils;

const
  // Os eventos
  xKeyPress = 2;
  xKeyRelease = 3;
  xButtonPress = 4;
  xButtonRelease = 5;
  xMotionNotify = 6;
  xEnterNotify = 7;
  xLeaveNotify = 8;
  xFocusIn = 9;
  xFocusOut = 10;
  xExpose = 12;
  xUnmapNotify = 18;
  xMapNotify = 19;
  xConfigureNotify = 22;
  xPropertyNotify = 28;
  xSelectionClear = 29;
  xSelectionRequest = 30;
  xSelectionNotify = 31;
  xClientMessage = 33;
  xMappingNotify = 34;

  // Os pedidos
  xCreateWindow = 1;
  xChangeWindowAttributes = 2;
  xDestroyWindow = 4;
  xMapWindow = 8;
  xUnmapWindow = 10;
  xConfigureWindow = 12;
  xInternAtom = 16;
  xChangeProperty = 18;
  xDeleteProperty = 19;
  xGetProperty = 20;
  xSetSelectionOwner = 22;
  xConvertSelection = 24;
  xSendEvent = 25;
  xQueryPointer = 38;
  xTranslateCoordinates = 40;
  xSetInputFocus = 42;
  xOpenFont = 45;
  xCreatePixmap = 53;
  xCreateGC = 55;
  xPutImage = 72;
  xGetImage = 73;
  xCreateCursor = 93;
  xCreateGlyphCursor = 94;
  xGetKeyboardMapping = 101;

  // Os nomes que já têm número
  aAtom = 4;
  aCardinal = 6;
  aString = 31;
  aResourceManager = 23;
  aWindow = 33;
  aWMHints = 35;
  aWMName = 39;
  aWMNormalHints = 40;
  aWMSizeHints = 41;
  aWMClass = 67;
  aWMTransientFor = 68;

type
  EX11 = class(Exception);

  { Um evento, um erro ou o começo de uma resposta: sempre 32 bytes }
  TX11Event = record
    case Integer of
      0: (Bytes: array[0..31] of Byte);
      1: (Words: array[0..15] of Word);
      2: (Longs: array[0..7] of Cardinal);
      3: (Shorts: array[0..15] of SmallInt);
  end;

  { TX11 }

  TX11 = class
  private
    FSocket: LongInt;
    FIn, FOut: TBytes;
    FInStart, FInCount, FOutCount, FStart: Integer;
    FSequence: Word;
    FOpen: Boolean;
    FNextId, FIdStep: Cardinal;
    FEvents: array of TX11Event;
    FFirst, FCount: Integer;
    procedure Connect(const ADisplay: String);
    procedure Setup(const ADisplay: String);
    function ReadAhead(AWait: Integer): Boolean;
    procedure Need(ACount: Integer);
    procedure Skip(ACount: Integer);
    function TakeMessage(out AEvent: TX11Event; out AExtra: TBytes): Boolean;
    procedure Keep(const AEvent: TX11Event);
  public
    Root, RootVisual: Cardinal;
    Depth: Byte;
    ScreenWidth, ScreenHeight: Integer;
    FirstKey, LastKey: Byte;
    MaxRequest: Integer;  // em bytes
    // Os pedidos que o servidor recusou, e o último: o código do erro e o do pedido
    Errors: Integer;
    LastError: String;
    constructor Create;
    destructor Destroy; override;
    function NewId: Cardinal;
    // Um pedido: Start, os valores e Finish. AData é o segundo byte dele
    procedure Start(ACode: Byte; AData: Byte = 0);
    procedure Put8(AValue: Byte);
    procedure Put16(AValue: Integer);
    procedure Put32(AValue: Cardinal);
    procedure PutBytes(const ABytes; ACount: Integer);
    procedure PutText(const AText: RawByteString);
    // Devolve o número do pedido, que vem nos eventos causados por ele
    function Finish: Word;
    procedure Flush;
    // Envia tudo e espera a resposta do último pedido. Falso: o servidor recusou
    function Reply(out AAnswer: TX11Event; out AExtra: TBytes): Boolean;
    // O próximo evento, esperando até AWait milésimos. Negativo: sem limite
    function Next(out AEvent: TX11Event; AWait: Integer): Boolean;
    // Olha o próximo que já chegou, sem tirar da fila
    function Peek(out AEvent: TX11Event): Boolean;
    // Procura um evento que ainda vai chegar, e deixa os outros na fila
    function WaitFor(ACode: Byte; AWindow: Cardinal; AWait: Integer; out AEvent: TX11Event): Boolean;
    function Atom(const AName: String): Cardinal;
    procedure SetProperty(AWindow, AProperty, AType: Cardinal; AFormat: Byte; const AData; ACount: Integer);
    procedure SetText(AWindow, AProperty, AType: Cardinal; const AText: RawByteString);
    function GetProperty(AWindow, AProperty: Cardinal; ADelete: Boolean; out AType: Cardinal): RawByteString;
    property Sequence: Word read FSequence;
  end;

implementation

uses
  BaseUnix, Math, Sockets;

const
  Chunk = 65536;
  MSG_NOSIGNAL = $4000;

type
  TLocalAddress = packed record
    Family: Word;
    Path: array[0..107] of Char;
  end;

constructor TX11.Create;
var
  Display: String;
begin
  inherited Create;
  FSocket := -1;
  Display := GetEnvironmentVariable('DISPLAY');
  if Display = '' then
    raise EX11.Create('O programa precisa de uma área de trabalho: a variável DISPLAY está vazia.');
  SetLength(FOut, Chunk);
  Connect(Display);
  Setup(Display);
  FpFcntl(FSocket, F_SETFL, FpFcntl(FSocket, F_GETFL) or O_NONBLOCK);
end;

destructor TX11.Destroy;
begin
  if FSocket >= 0 then
    CloseSocket(FSocket);
  inherited Destroy;
end;

{ ":0", ":0.0", "unix:0" ou "máquina:10.0" }
procedure SplitDisplay(const ADisplay: String; out AHost: String; out ANumber: Integer);
var
  At_, Dot: Integer;
  Rest: String;
begin
  At_ := LastDelimiter(':', ADisplay);
  AHost := Copy(ADisplay, 1, At_ - 1);
  Rest := Copy(ADisplay, At_ + 1, MaxInt);
  Dot := Pos('.', Rest);
  if Dot > 0 then
    SetLength(Rest, Dot - 1);
  ANumber := StrToIntDef(Rest, 0);
end;

procedure TX11.Connect(const ADisplay: String);
var
  Host: String;
  Number, Count: Integer;
  Local: TLocalAddress;
  Path: String;
  Net: TInetSockAddr;

  function TryLocal(const AName: String): Boolean;
  begin
    Local := Default(TLocalAddress);
    Local.Family := AF_UNIX;
    Move(AName[1], Local.Path[0], Length(AName));
    Count := SizeOf(Local.Family) + Length(AName);
    if AName[1] <> #0 then
      Inc(Count);
    FSocket := fpSocket(AF_UNIX, SOCK_STREAM, 0);
    Result := (FSocket >= 0) and (fpConnect(FSocket, @Local, Count) = 0);
    if not Result and (FSocket >= 0) then
    begin
      CloseSocket(FSocket);
      FSocket := -1;
    end;
  end;

begin
  SplitDisplay(ADisplay, Host, Number);
  if (Host = '') or (Host = 'unix') then
  begin
    Path := '/tmp/.X11-unix/X' + IntToStr(Number);
    // O Linux também aceita o nome que não aparece no disco
    if TryLocal(Path) or TryLocal(#0 + Path) then
      Exit;
  end
  else
  begin
    if Host = 'localhost' then
      Host := '127.0.0.1';
    Net := Default(TInetSockAddr);
    Net.sin_family := AF_INET;
    Net.sin_port := htons(6000 + Number);
    Net.sin_addr := StrToNetAddr(Host);
    FSocket := fpSocket(AF_INET, SOCK_STREAM, 0);
    if (FSocket >= 0) and (fpConnect(FSocket, @Net, SizeOf(Net)) = 0) then
      Exit;
  end;
  raise EX11.CreateFmt('Não consegui falar com o servidor gráfico "%s".', [ADisplay]);
end;

{ A senha do servidor, que fica em um arquivo da pessoa }
function FindCookie(ANumber: Integer): RawByteString;
var
  FileName: String;
  Data: TMemoryStream;
  Name, Value, Number: RawByteString;

  function Take: RawByteString;
  var
    Count: Integer;
  begin
    Result := '';
    if Data.Position + 2 > Data.Size then
      Exit;
    Count := Data.ReadByte shl 8;
    Count := Count or Data.ReadByte;
    if Data.Position + Count > Data.Size then
      Exit;
    SetLength(Result, Count);
    if Count > 0 then
      Data.ReadBuffer(Result[1], Count);
  end;

begin
  Result := '';
  FileName := GetEnvironmentVariable('XAUTHORITY');
  if FileName = '' then
    FileName := GetEnvironmentVariable('HOME') + '/.Xauthority';
  if not FileExists(FileName) then
    Exit;
  Data := TMemoryStream.Create;
  try
    try
      Data.LoadFromFile(FileName);
    except
      // Sem ela, o servidor ainda pode aceitar
      Exit;
    end;
    while Data.Position + 2 <= Data.Size do
    begin
      Data.Position := Data.Position + 2;  // a família do endereço
      Take;
      Number := Take;
      Name := Take;
      Value := Take;
      if (Name = 'MIT-MAGIC-COOKIE-1') and ((Number = '') or (Number = IntToStr(ANumber))) then
        Exit(Value);
    end;
  finally
    Data.Free;
  end;
end;

procedure TX11.Setup(const ADisplay: String);
const
  CookieName = 'MIT-MAGIC-COOKIE-1';
var
  Host, Name: String;
  Cookie: RawByteString;
  Number, At_, I, Formats: Integer;
  Extra: TBytes;
  Reason: String;
  PixelBits: Integer;
  Head: array[0..7] of Byte;

  function Get16(AOffset: Integer): Integer;
  begin
    Result := Extra[AOffset] or Extra[AOffset + 1] shl 8;
  end;

  function Get32(AOffset: Integer): Cardinal;
  begin
    Result := Cardinal(Get16(AOffset)) or Cardinal(Get16(AOffset + 2)) shl 16;
  end;

begin
  SplitDisplay(ADisplay, Host, Number);
  Cookie := FindCookie(Number);
  Name := '';
  if Cookie <> '' then
    Name := CookieName;
  Put8(Ord('l'));
  Put8(0);
  Put16(11);
  Put16(0);
  Put16(Length(Name));
  Put16(Length(Cookie));
  Put16(0);
  PutText(Name);
  PutText(Cookie);
  Flush;
  Need(8);
  Move(FIn[FInStart], Head[0], 8);
  Skip(8);
  At_ := (Head[6] or Head[7] shl 8) * 4;
  Need(At_);
  Extra := nil;
  SetLength(Extra, At_);
  Move(FIn[FInStart], Extra[0], At_);
  Skip(At_);
  if Head[0] <> 1 then
  begin
    SetString(Reason, PChar(@Extra[0]), Min(Integer(Head[1]), At_));
    raise EX11.CreateFmt('O servidor gráfico não aceitou o programa: %s', [Trim(Reason)]);
  end;
  FNextId := Get32(4);
  I := 0;
  while (Get32(8) shr I) and 1 = 0 do
    Inc(I);
  FIdStep := 1 shl I;
  MaxRequest := Get16(18) * 4;
  Formats := Extra[21];
  FirstKey := Extra[26];
  LastKey := Extra[27];
  // O nome do fabricante, e a tela depois dos formatos
  At_ := 32 + (Get16(16) + 3) div 4 * 4;
  Root := Get32(At_ + Formats * 8);
  ScreenWidth := Get16(At_ + Formats * 8 + 20);
  ScreenHeight := Get16(At_ + Formats * 8 + 22);
  RootVisual := Get32(At_ + Formats * 8 + 32);
  Depth := Extra[At_ + Formats * 8 + 38];
  PixelBits := 0;
  for I := 0 to Formats - 1 do
    if Extra[At_ + I * 8] = Depth then
      PixelBits := Extra[At_ + I * 8 + 1];
  if (PixelBits <> 32) or (Extra[22] <> 0) then
    raise EX11.Create('O LMX precisa de uma tela com milhões de cores.');
end;

{ Junta o que chegou. Falso: nada no tempo pedido }
function TX11.ReadAhead(AWait: Integer): Boolean;
var
  Poll: TPollFd;
  Count: Integer;
begin
  Poll := Default(TPollFd);
  Poll.fd := FSocket;
  Poll.events := POLLIN;
  repeat
    Count := FpPoll(@Poll, 1, AWait);
  until (Count >= 0) or (fpgeterrno <> ESysEINTR);
  Result := Count > 0;
  if not Result then
    Exit;
  if FInStart > 0 then
  begin
    Move(FIn[FInStart], FIn[0], FInCount);
    FInStart := 0;
  end;
  if Length(FIn) - FInCount < Chunk then
    SetLength(FIn, FInCount + 2 * Chunk);
  Count := fpRecv(FSocket, @FIn[FInCount], Length(FIn) - FInCount, 0);
  if Count > 0 then
    Inc(FInCount, Count)
  else if (Count = 0) or (fpgeterrno <> ESysEAGAIN) and (fpgeterrno <> ESysEINTR) then
    raise EX11.Create('O servidor gráfico fechou a conversa.');
end;

procedure TX11.Need(ACount: Integer);
begin
  while FInCount < ACount do
    ReadAhead(-1);
end;

procedure TX11.Skip(ACount: Integer);
begin
  Inc(FInStart, ACount);
  Dec(FInCount, ACount);
end;

function TX11.NewId: Cardinal;
begin
  Result := FNextId;
  Inc(FNextId, FIdStep);
end;

procedure TX11.Start(ACode: Byte; AData: Byte);
begin
  if FOpen then
    raise EX11.Create('Um pedido ao servidor gráfico começou no meio de outro.');
  FOpen := True;
  FStart := FOutCount;
  Put8(ACode);
  Put8(AData);
  Put16(0);
end;

procedure TX11.PutBytes(const ABytes; ACount: Integer);
begin
  if FOutCount + ACount > Length(FOut) then
    SetLength(FOut, (FOutCount + ACount) * 2);
  if ACount > 0 then
    Move(ABytes, FOut[FOutCount], ACount);
  Inc(FOutCount, ACount);
end;

procedure TX11.Put8(AValue: Byte);
begin
  PutBytes(AValue, 1);
end;

procedure TX11.Put16(AValue: Integer);
var
  Value: Word;
begin
  Value := Word(AValue);
  PutBytes(Value, 2);
end;

procedure TX11.Put32(AValue: Cardinal);
begin
  PutBytes(AValue, 4);
end;

{ Com o que falta para fechar quatro bytes }
procedure TX11.PutText(const AText: RawByteString);
begin
  if AText <> '' then
    PutBytes(AText[1], Length(AText));
  while FOutCount and 3 <> 0 do
    Put8(0);
end;

function TX11.Finish: Word;
var
  Size: Word;
begin
  while (FOutCount - FStart) and 3 <> 0 do
    Put8(0);
  Size := (FOutCount - FStart) div 4;
  Move(Size, FOut[FStart + 2], 2);
  FOpen := False;
  Inc(FSequence);
  Result := FSequence;
  // Os pedidos começam em um múltiplo de quatro, e o PutText conta com isso
  if FOutCount > Chunk * 4 then
    Flush;
end;

procedure TX11.Flush;
var
  Sent, Count: Integer;
  Poll: TPollFd;
begin
  Sent := 0;
  while Sent < FOutCount do
  begin
    Count := fpSend(FSocket, @FOut[Sent], FOutCount - Sent, MSG_NOSIGNAL);
    if Count > 0 then
    begin
      Inc(Sent, Count);
      Continue;
    end;
    if fpgeterrno = ESysEINTR then
      Continue;
    if fpgeterrno <> ESysEAGAIN then
      raise EX11.Create('O servidor gráfico fechou a conversa.');
    // Ele pode estar parado esperando que os eventos dele sejam lidos
    Poll := Default(TPollFd);
    Poll.fd := FSocket;
    Poll.events := POLLIN or POLLOUT;
    FpPoll(@Poll, 1, -1);
    if Poll.revents and POLLIN <> 0 then
      ReadAhead(0);
  end;
  FOutCount := 0;
end;

{ Tira do que chegou uma mensagem inteira }
function TX11.TakeMessage(out AEvent: TX11Event; out AExtra: TBytes): Boolean;
var
  Size: Integer;
begin
  AExtra := nil;
  Result := False;
  if FInCount < 32 then
    Exit;
  Move(FIn[FInStart], AEvent, 32);
  Size := 0;
  // Uma resposta, ou um evento de extensão
  if (AEvent.Bytes[0] = 1) or (AEvent.Bytes[0] and $7F = 35) then
    Size := AEvent.Longs[1] * 4;
  if FInCount < 32 + Size then
    Exit;
  if Size > 0 then
  begin
    SetLength(AExtra, Size);
    Move(FIn[FInStart + 32], AExtra[0], Size);
  end;
  Skip(32 + Size);
  Result := True;
  if AEvent.Bytes[0] = 0 then
  begin
    Inc(Errors);
    LastError := Format('erro %d no pedido %d (%x)', [AEvent.Bytes[1], AEvent.Bytes[10], AEvent.Longs[1]]);
  end;
end;

procedure TX11.Keep(const AEvent: TX11Event);
var
  I: Integer;
  Bigger: array of TX11Event;
begin
  if FCount = Length(FEvents) then
  begin
    Bigger := nil;
    SetLength(Bigger, FCount * 2 + 64);
    for I := 0 to FCount - 1 do
      Bigger[I] := FEvents[(FFirst + I) mod Length(FEvents)];
    FEvents := Bigger;
    FFirst := 0;
  end;
  FEvents[(FFirst + FCount) mod Length(FEvents)] := AEvent;
  Inc(FCount);
end;

function TX11.Reply(out AAnswer: TX11Event; out AExtra: TBytes): Boolean;
begin
  Flush;
  while True do
  begin
    while not TakeMessage(AAnswer, AExtra) do
      ReadAhead(-1);
    case AAnswer.Bytes[0] of
      0:
        // O erro de um pedido anterior não interessa: o efeito dele só não aconteceu
        if AAnswer.Words[1] = FSequence then
          Exit(False);
      1:
        if AAnswer.Words[1] = FSequence then
          Exit(True);
    else
      Keep(AAnswer);
    end;
  end;
end;

function TX11.Peek(out AEvent: TX11Event): Boolean;
var
  Extra: TBytes;
begin
  if FCount = 0 then
  begin
    ReadAhead(0);
    while TakeMessage(AEvent, Extra) do
      if AEvent.Bytes[0] > 1 then
        Keep(AEvent);
  end;
  Result := FCount > 0;
  if Result then
    AEvent := FEvents[FFirst];
end;

function TX11.Next(out AEvent: TX11Event; AWait: Integer): Boolean;
begin
  Flush;
  Result := Peek(AEvent);
  if not Result and (AWait <> 0) then
  begin
    ReadAhead(AWait);
    Result := Peek(AEvent);
  end;
  if not Result then
    Exit;
  FFirst := (FFirst + 1) mod Length(FEvents);
  Dec(FCount);
end;

function TX11.WaitFor(ACode: Byte; AWindow: Cardinal; AWait: Integer; out AEvent: TX11Event): Boolean;
var
  Limit: QWord;
  Extra: TBytes;
  At_: Integer;
begin
  Flush;
  Result := False;
  // Onde cada evento diz de que janela é
  At_ := 1;
  if ACode = xSelectionNotify then
    At_ := 2;
  Limit := GetTickCount64 + AWait;
  while True do
  begin
    while TakeMessage(AEvent, Extra) do
      if (AEvent.Bytes[0] and $7F = ACode) and (AEvent.Longs[At_] = AWindow) then
        Exit(True)
      else if AEvent.Bytes[0] > 1 then
        Keep(AEvent);
    if GetTickCount64 >= Limit then
      Exit;
    ReadAhead(50);
  end;
end;

function TX11.Atom(const AName: String): Cardinal;
var
  Answer: TX11Event;
  Extra: TBytes;
begin
  Start(xInternAtom);
  Put16(Length(AName));
  Put16(0);
  PutText(AName);
  Finish;
  Result := 0;
  if Reply(Answer, Extra) then
    Result := Answer.Longs[2];
end;

{ ACount: quantos itens de AFormat bits }
procedure TX11.SetProperty(AWindow, AProperty, AType: Cardinal; AFormat: Byte; const AData; ACount: Integer);
var
  Size, Step, At_, Part: Integer;
  Mode: Byte;
begin
  Size := AFormat div 8;
  Step := (MaxRequest - 32) div 4 * 4 div Size;
  At_ := 0;
  Mode := 0;
  // O que não cabe em um pedido vai em outros, no fim do primeiro
  repeat
    Part := Min(ACount - At_, Step);
    Start(xChangeProperty, Mode);
    Put32(AWindow);
    Put32(AProperty);
    Put32(AType);
    Put8(AFormat);
    Put8(0);
    Put16(0);
    Put32(Part);
    PutBytes(PByte(@AData)[At_ * Size], Part * Size);
    Finish;
    Inc(At_, Part);
    Mode := 2;
  until At_ >= ACount;
end;

procedure TX11.SetText(AWindow, AProperty, AType: Cardinal; const AText: RawByteString);
begin
  SetProperty(AWindow, AProperty, AType, 8, PChar(AText)^, Length(AText));
end;

function TX11.GetProperty(AWindow, AProperty: Cardinal; ADelete: Boolean; out AType: Cardinal): RawByteString;
var
  Answer: TX11Event;
  Extra: TBytes;
  Count, Old: Integer;
  Left_: Cardinal;
begin
  Result := '';
  AType := 0;
  repeat
    Start(xGetProperty, Ord(ADelete));
    Put32(AWindow);
    Put32(AProperty);
    Put32(0);
    Put32(Length(Result) div 4);
    Put32(65536);
    Finish;
    if not Reply(Answer, Extra) or (Answer.Bytes[1] = 0) then
      Exit;
    AType := Answer.Longs[2];
    Left_ := Answer.Longs[3];
    Count := Min(Integer(Answer.Longs[4]) * (Answer.Bytes[1] div 8), Length(Extra));
    Old := Length(Result);
    SetLength(Result, Old + Count);
    if Count > 0 then
      Move(Extra[0], Result[Old + 1], Count);
  until (Left_ = 0) or (Count = 0);
end;

end.
