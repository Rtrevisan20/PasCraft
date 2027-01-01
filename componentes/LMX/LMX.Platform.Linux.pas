unit LMX.Platform.Linux;

{$mode objfpc}{$H+}
{$R-}{$Q-}

{
  A janela do LMX no Linux, pelo protocolo X11 (LMX.X11), sem nenhuma biblioteca do sistema. O
  desenho é o mesmo do Windows, e vai pronto para o servidor gráfico.
}

interface

uses
  LMX.X11;

// O acento ADead do teclado com a letra ALetter. Sem uma letra que o aceite, saem os dois
function LMXCompose(ADead, ALetter: Cardinal): UnicodeString;
// A conversa com o servidor gráfico, para os testes
function LMXServer: TX11;

implementation

uses
  fpwidestring, BaseUnix, Linux, Classes, SysUtils, Types, Math, LMX.Canvas, LMX.Graphics, LMX.Controls,
  LMX.Platform, LMX.Keys;

const
  BlinkTime = 530;
  TipDelay = 500;
  TipTime = 6000;
  ClickTime = 400;
  // O desenho espera os eventos que já chegaram, mas não para sempre
  PaintDelay = 25;

  // As máscaras do teclado e do mouse
  msShift = $01;
  msLock = $02;
  msControl = $04;
  msAlt = $08;
  msNumLock = $10;
  msAltGr = $80;
  msButtons = $1F00;

type
  TLinuxPlatform = class;

  { TLinuxWindow }

  TLinuxWindow = class(TLMXWindow)
  private
    FPlace: TLinuxPlatform;
    FGraphics: Cardinal;
    FWidth, FHeight: Integer;
    FDirty: TRect;
    FDirtySince: QWord;
    FShown, FStopped, FActive, FInside: Boolean;
    FResized: Word;        // o pedido do último tamanho: os avisos de antes dele não valem mais
    FCursor: TCursor;
    FBlinkAt, FTipAt, FTipEnd: QWord;
    FTipText: String;
    FTipWindow: Cardinal;
    procedure Hints;
    procedure Paint;
    procedure Sized(AWidth, AHeight: Integer);
    procedure PointAt(AX, AY: Integer);
    procedure ShowTipWindow;
    procedure HideTipWindow;
  public
    destructor Destroy; override;
    procedure Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt); override;
    procedure Close; override;
    procedure SetTitle(const ATitle: String); override;
    procedure SetBehind(ABehind: PtrUInt); override;
    procedure Show; override;
    procedure Hide; override;
    procedure Minimize; override;
    function Visible: Boolean; override;
    function Minimized: Boolean; override;
    function ClientSize: TSize; override;
    procedure Resize(AWidth, AHeight: Integer); override;
    function NeedBits: Boolean; override;
    procedure Redraw(const AArea: TRect); override;
    procedure StartBlink; override;
    procedure Capture(AOn: Boolean); override;
    procedure Tip(const AText: String); override;
    procedure Post(ATask: TLMXTask); override;
    procedure PostClose; override;
    procedure Send(ATask: TLMXTask); override;
  end;

  TWaiting = record
    Window: Cardinal;
    Close: Boolean;
    Task: TLMXTask;
  end;

  { TLinuxPlatform }

  TLinuxPlatform = class(TLMXPlatform)
  private
    FX: TX11;
    FWindows: TFPList;
    FWaiting: array of TWaiting;
    FQuit: Boolean;
    FScale: Single;
    FHelper: Cardinal;      // a janela escondida que fica com a área de transferência
    FCopied: RawByteString;
    FOwnsClipboard: Boolean;
    FKeys: array of Cardinal;
    FKeyWidth: Integer;
    FDown: array[Byte] of Boolean;
    FDead: Cardinal;
    FCursors: array[TCursor] of Cardinal;
    FCursorFont: Cardinal;
    FClickTime: Cardinal;
    FClickButton, FClickX, FClickY: Integer;
    // Os nomes que o servidor numera
    FProtocols, FDelete, FPing, FNetName, FUtf8, FChangeState, FNetState, FModal, FNetType,
    FTypeDialog, FClipboard, FTargets, FPlain, FTextAtom, FIncr, FPaste: Cardinal;
    function GetX: TX11;
    procedure ReadScale;
    procedure ReadKeys;
    function CursorFor(ACursor: TCursor): Cardinal;
    function Find(AWindow: Cardinal): TLinuxWindow;
    function KeySymbol(ACode: Byte; AState: Word): Cardinal;
    procedure KeyPress(AWindow: TLinuxWindow; const AEvent: TX11Event);
    procedure KeyRelease(AWindow: TLinuxWindow; const AEvent: TX11Event);
    procedure Button(AWindow: TLinuxWindow; const AEvent: TX11Event; ADown: Boolean);
    procedure GiveClipboard(const AEvent: TX11Event);
    procedure Handle(const AEvent: TX11Event);
    procedure RunWaiting;
    procedure Wait(AWindow: Cardinal; AClose: Boolean; ATask: TLMXTask);
    procedure Failed(AError: Exception);
    procedure PutImage(AWindow, AGraphics: Cardinal; ABits: Pointer; AWidth: Integer; const AArea: TRect);
    function Ask(const AText: String; const AButtons: array of String): Integer;
    property X: TX11 read GetX;
  public
    constructor Create;
    destructor Destroy; override;
    function NewWindow(AOwner: ILMXWindowOwner): TLMXWindow; override;
    function NextEvent: Boolean; override;
    procedure Quit; override;
    function ActiveWindow: PtrUInt; override;
    procedure Activate(AWindow: PtrUInt); override;
    function StopWindows: TObject; override;
    procedure ResumeWindows(AStopped: TObject); override;
    procedure CopyText(AWindow: PtrUInt; const AText: UnicodeString); override;
    function PasteText: UnicodeString; override;
    procedure ShowMessage(const AText: String); override;
    function Confirm(AWindow: PtrUInt; const AText: String): Boolean; override;
    function ProgramFile: String; override;
    function Milliseconds: Double; override;
  end;

  { Um aviso, com um ou mais botões }

  TMessageBox = class(TComponent, ILMXWindowOwner)
  private
    FWindow: TLMXWindow;
    FLines: TStringArray;
    FButtons: array of String;
    FChosen, FOver, FPressed, FAnswer: Integer;
    FDone: Boolean;
    FWidth, FHeight: Integer;
    FLine, FAscent: Single;
    function ButtonRect(AIndex: Integer): TLMXRect;
    function ButtonAt(AX, AY: Integer): Integer;
    procedure Answer(AIndex: Integer);
    procedure RedrawAll;
    // ILMXWindowOwner
    procedure WindowPaint(const AArea: TRect);
    procedure WindowResized;
    procedure WindowScaled;
    procedure WindowMouse(AAction: TLMXMouseAction; AButton: TMouseButton; AShift: TShiftState;
      ADouble, AHeld: Boolean; AX, AY: Integer);
    procedure WindowWheel(ADelta: Integer; AShift: TShiftState; AX, AY: Integer);
    procedure WindowLeave;
    procedure WindowCancel;
    function WindowCursor(AX, AY: Integer): TCursor;
    function WindowKeyDown(var AKey: Word; AShift: TShiftState; ASystem, ARepeated: Boolean): Boolean;
    function WindowKeyUp(var AKey: Word; AShift: TShiftState): Boolean;
    procedure WindowText(const AText: UnicodeString);
    procedure WindowActive(AActive: Boolean);
    procedure WindowBlink;
    procedure WindowClose;
    procedure WindowTask(ATask: TLMXTask);
    procedure WindowGone;
    procedure WindowLimits(out AMin, AMax: TPoint);
  public
    destructor Destroy; override;
  end;

function ShiftState(AState: Word): TShiftState;
begin
  Result := [];
  if AState and msShift <> 0 then
    Include(Result, ssShift);
  if AState and msControl <> 0 then
    Include(Result, ssCtrl);
  if AState and msAlt <> 0 then
    Include(Result, ssAlt);
  if AState and $100 <> 0 then
    Include(Result, ssLeft);
  if AState and $200 <> 0 then
    Include(Result, ssMiddle);
  if AState and $400 <> 0 then
    Include(Result, ssRight);
end;

{ TLinuxWindow }

destructor TLinuxWindow.Destroy;
begin
  Close;
  FreeMem(FBits);
  inherited Destroy;
end;

procedure TLinuxWindow.Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt);
const
  // Os eventos das teclas, do mouse, do foco, do tamanho e do que precisa ser desenhado
  Events = $1 or $2 or $4 or $8 or $10 or $20 or $40 or $8000 or $20000 or $200000 or $400000;
var
  X: TX11;
  Id: Cardinal;
  Wanted: array[0..1] of Cardinal;
  Name: RawByteString;
begin
  X := FPlace.X;
  FScale := FPlace.FScale;
  FWidth := 100;
  FHeight := 100;
  Id := X.NewId;
  X.Start(xCreateWindow, X.Depth);
  X.Put32(Id);
  X.Put32(X.Root);
  X.Put16(ALeft);
  X.Put16(ATop);
  X.Put16(FWidth);
  X.Put16(FHeight);
  X.Put16(0);
  X.Put16(1);
  X.Put32(X.RootVisual);
  // Sem fundo, ao aumentar a janela não pisca. O canto de cima fica parado
  X.Put32($1 or $10 or $800);
  X.Put32(0);
  X.Put32(1);
  X.Put32(Events);
  X.Finish;
  FGraphics := X.NewId;
  X.Start(xCreateGC);
  X.Put32(FGraphics);
  X.Put32(Id);
  X.Put32(0);
  X.Finish;
  FHandle := Id;
  FCursor := crNone;
  FShown := False;
  FDirty := Rect(0, 0, 0, 0);
  FPlace.FWindows.Add(Self);
  Wanted[0] := FPlace.FDelete;
  Wanted[1] := FPlace.FPing;
  X.SetProperty(Id, FPlace.FProtocols, aAtom, 32, Wanted, 2);
  Name := ExtractFileName(FPlace.ProgramFile);
  X.SetText(Id, aWMClass, aString, Name + #0 + Name + #0);
  SetTitle(ATitle);
  SetBehind(ABehind);
end;

procedure TLinuxWindow.Close;
var
  X: TX11;
  Old: Cardinal;
begin
  if FHandle = 0 then
    Exit;
  HideTipWindow;
  X := FPlace.X;
  Old := FHandle;
  FHandle := 0;
  FBlinkAt := 0;
  FShown := False;
  FActive := False;
  FPlace.FWindows.Remove(Self);
  X.Start(xDestroyWindow);
  X.Put32(Old);
  X.Finish;
  X.Flush;
  FOwner.WindowGone;
end;

procedure TLinuxWindow.SetTitle(const ATitle: String);
begin
  FPlace.X.SetText(FHandle, FPlace.FNetName, FPlace.FUtf8, ATitle);
  FPlace.X.SetText(FHandle, aWMName, FPlace.FUtf8, ATitle);
end;

procedure TLinuxWindow.SetBehind(ABehind: PtrUInt);
var
  Value: Cardinal;
begin
  if ABehind = 0 then
  begin
    FPlace.X.Start(xDeleteProperty);
    FPlace.X.Put32(FHandle);
    FPlace.X.Put32(aWMTransientFor);
    FPlace.X.Finish;
    FPlace.X.Start(xDeleteProperty);
    FPlace.X.Put32(FHandle);
    FPlace.X.Put32(FPlace.FNetState);
    FPlace.X.Finish;
    Exit;
  end;
  Value := ABehind;
  FPlace.X.SetProperty(FHandle, aWMTransientFor, aWindow, 32, Value, 1);
  FPlace.X.SetProperty(FHandle, FPlace.FNetState, aAtom, 32, FPlace.FModal, 1);
  FPlace.X.SetProperty(FHandle, FPlace.FNetType, aAtom, 32, FPlace.FTypeDialog, 1);
end;

{ O menor e o maior tamanho, que o gerenciador de janelas respeita }
procedure TLinuxWindow.Hints;
var
  Values: array[0..17] of Cardinal;
  Least, Most: TPoint;
begin
  FOwner.WindowLimits(Least, Most);
  FillChar(Values, SizeOf(Values), 0);
  // O lugar é o do formulário
  Values[0] := 4;
  if (Least.X > 0) or (Least.Y > 0) then
  begin
    Values[0] := Values[0] or 16;
    Values[5] := Max(Least.X, 1);
    Values[6] := Max(Least.Y, 1);
  end;
  if (Most.X > 0) or (Most.Y > 0) then
  begin
    Values[0] := Values[0] or 32;
    Values[7] := IfThen(Most.X > 0, Most.X, 32767);
    Values[8] := IfThen(Most.Y > 0, Most.Y, 32767);
  end;
  FPlace.X.SetProperty(FHandle, aWMNormalHints, aWMSizeHints, 32, Values, 18);
end;

procedure TLinuxWindow.Show;
begin
  Hints;
  FPlace.X.Start(xMapWindow);
  FPlace.X.Put32(FHandle);
  FPlace.X.Finish;
  FShown := True;
  Redraw(Rect(0, 0, FWidth, FHeight));
end;

procedure TLinuxWindow.Hide;
var
  X: TX11;
begin
  if not FShown then
    Exit;
  HideTipWindow;
  FShown := False;
  FInside := False;
  X := FPlace.X;
  X.Start(xUnmapWindow);
  X.Put32(FHandle);
  X.Finish;
  // O gerenciador de janelas espera também este aviso
  X.Start(xSendEvent);
  X.Put32(X.Root);
  X.Put32($180000);
  X.Put8(xUnmapNotify);
  X.Put8(0);
  X.Put16(0);
  X.Put32(X.Root);
  X.Put32(FHandle);
  X.Put32(0);
  X.Put32(0);
  X.Put32(0);
  X.Put32(0);
  X.Put32(0);
  X.Finish;
end;

{ Uma mensagem para a janela AWindow, enviada a ATo }
procedure SendClient(X: TX11; ATo, AMask, AWindow, AType: Cardinal; const AData: array of Cardinal);
var
  I: Integer;
begin
  X.Start(xSendEvent);
  X.Put32(ATo);
  X.Put32(AMask);
  X.Put8(xClientMessage);
  X.Put8(32);
  X.Put16(0);
  X.Put32(AWindow);
  X.Put32(AType);
  for I := 0 to 4 do
    if I <= High(AData) then
      X.Put32(AData[I])
    else
      X.Put32(0);
  X.Finish;
end;

procedure TLinuxWindow.Minimize;
begin
  SendClient(FPlace.X, FPlace.X.Root, $180000, FHandle, FPlace.FChangeState, [3]);
end;

function TLinuxWindow.Visible: Boolean;
begin
  Result := (FHandle <> 0) and FShown;
end;

function TLinuxWindow.Minimized: Boolean;
begin
  // Uma janela minimizada não muda de tamanho no X11
  Result := False;
end;

function TLinuxWindow.ClientSize: TSize;
begin
  Result.cx := 0;
  Result.cy := 0;
  if FHandle = 0 then
    Exit;
  Result.cx := FWidth;
  Result.cy := FHeight;
end;

procedure TLinuxWindow.Resize(AWidth, AHeight: Integer);
var
  X: TX11;
begin
  AWidth := EnsureRange(AWidth, 1, 32000);
  AHeight := EnsureRange(AHeight, 1, 32000);
  X := FPlace.X;
  X.Start(xConfigureWindow);
  X.Put32(FHandle);
  X.Put16(4 or 8);
  X.Put16(0);
  X.Put32(AWidth);
  X.Put32(AHeight);
  FResized := X.Finish;
  FWidth := AWidth;
  FHeight := AHeight;
  if FShown then
    Hints;
end;

procedure TLinuxWindow.Sized(AWidth, AHeight: Integer);
begin
  if (AWidth = FWidth) and (AHeight = FHeight) then
    Exit;
  FWidth := AWidth;
  FHeight := AHeight;
  Redraw(Rect(0, 0, FWidth, FHeight));
  FOwner.WindowResized;
end;

function TLinuxWindow.NeedBits: Boolean;
var
  W, H: Integer;
begin
  W := Max(FWidth, 1);
  H := Max(FHeight, 1);
  Result := (FBits = nil) or (W <> FPixelWidth) or (H <> FPixelHeight);
  if not Result then
    Exit;
  ReAllocMem(FBits, W * H * 4);
  FillChar(FBits^, W * H * 4, 0);
  FPixelWidth := W;
  FPixelHeight := H;
end;

procedure TLinuxWindow.Redraw(const AArea: TRect);
begin
  if (FHandle = 0) or (AArea.Right <= AArea.Left) or (AArea.Bottom <= AArea.Top) then
    Exit;
  if FDirty.Right <= FDirty.Left then
  begin
    FDirty := AArea;
    FDirtySince := GetTickCount64;
  end
  else
    FDirty := Rect(Min(FDirty.Left, AArea.Left), Min(FDirty.Top, AArea.Top),
      Max(FDirty.Right, AArea.Right), Max(FDirty.Bottom, AArea.Bottom));
end;

procedure TLinuxWindow.Paint;
var
  Area: TRect;
begin
  Area := FDirty;
  FDirty := Rect(0, 0, 0, 0);
  Area := Rect(Max(Area.Left, 0), Max(Area.Top, 0), Min(Area.Right, FWidth), Min(Area.Bottom, FHeight));
  if (Area.Right <= Area.Left) or (Area.Bottom <= Area.Top) then
    Exit;
  FOwner.WindowPaint(Area);
  if (FHandle <> 0) and (FBits <> nil) then
    FPlace.PutImage(FHandle, FGraphics, FBits, FPixelWidth, Area);
end;

procedure TLinuxWindow.StartBlink;
begin
  FBlinkAt := GetTickCount64 + BlinkTime;
end;

procedure TLinuxWindow.Capture(AOn: Boolean);
begin
  // No X11, a janela já fica com o mouse enquanto um botão está apertado
end;

procedure TLinuxWindow.PointAt(AX, AY: Integer);
var
  Shape: TCursor;
  Id: Cardinal;
begin
  Shape := FOwner.WindowCursor(AX, AY);
  if Shape = crDefault then
    Shape := crArrow;
  if (Shape = FCursor) and FInside then
    Exit;
  FCursor := Shape;
  // Antes do Start: o primeiro uso de um ponteiro também faz pedidos
  Id := FPlace.CursorFor(Shape);
  FPlace.X.Start(xChangeWindowAttributes);
  FPlace.X.Put32(FHandle);
  FPlace.X.Put32($4000);
  FPlace.X.Put32(Id);
  FPlace.X.Finish;
end;

procedure TLinuxWindow.Tip(const AText: String);
begin
  if AText = FTipText then
    Exit;
  HideTipWindow;
  FTipText := AText;
  FTipAt := 0;
  if AText <> '' then
    FTipAt := GetTickCount64 + TipDelay;
end;

{ A dica é uma janelinha sem moldura, perto do mouse }
procedure TLinuxWindow.ShowTipWindow;
var
  X: TX11;
  Answer: TX11Event;
  Extra, Dot: TBytes;
  Canvas: ILMXCanvas;
  Font: TLMXFontData;
  Lines: TStringArray;
  Pixels: Pointer;
  Ascent, Descent, Widest: Single;
  I, W, H, Left_, Top_: Integer;
  Graphics: Cardinal;
  Event: TX11Event;
begin
  FTipAt := 0;
  X := FPlace.X;
  X.Start(xQueryPointer);
  X.Put32(X.Root);
  X.Finish;
  if not X.Reply(Answer, Extra) then
    Exit;
  Font := LMXTextFont;
  Dot := nil;
  SetLength(Dot, 4);
  Canvas := LMXCreateSurface(@Dot[0], 1, 1, 4, 1);
  Lines := LMXBreakText(Canvas, FTipText, Font, 400);
  Canvas.FontHeight(Font, Ascent, Descent);
  Widest := 0;
  for I := 0 to High(Lines) do
    Widest := Max(Widest, Canvas.TextWidth(Lines[I], Font));
  Canvas := nil;
  W := Ceil((Widest + 16) * FScale);
  H := Ceil((Length(Lines) * (Ascent + Descent) + 10) * FScale);
  Left_ := Max(Min(Answer.Shorts[8] + 4, X.ScreenWidth - W), 0);
  Top_ := Answer.Shorts[9] + 22;
  // Embaixo não cabe: fica acima do mouse
  if Top_ + H > X.ScreenHeight then
    Top_ := Max(Answer.Shorts[9] - H - 6, 0);
  Pixels := GetMem(W * H * 4);
  try
    Canvas := LMXCreateSurface(Pixels, W, H, W * 4, FScale);
    Canvas.Clear($FFC8C8C8);
    Canvas.FillRound(LMXRect(1, 1, W / FScale - 1, H / FScale - 1), 0, $FFF9F9F9);
    for I := 0 to High(Lines) do
      Canvas.DrawText(Lines[I], 8, 5 + Ascent + I * (Ascent + Descent), Font, $FF333333);
    Canvas := nil;
    FTipWindow := X.NewId;
    X.Start(xCreateWindow, X.Depth);
    X.Put32(FTipWindow);
    X.Put32(X.Root);
    X.Put16(Left_);
    X.Put16(Top_);
    X.Put16(W);
    X.Put16(H);
    X.Put16(0);
    X.Put16(1);
    X.Put32(X.RootVisual);
    // Sem moldura, e avisando quando aparecer
    X.Put32($200 or $800);
    X.Put32(1);
    X.Put32($8000);
    X.Finish;
    X.SetProperty(FTipWindow, aWMTransientFor, aWindow, 32, FHandle, 1);
    X.Start(xMapWindow);
    X.Put32(FTipWindow);
    X.Finish;
    Graphics := X.NewId;
    X.Start(xCreateGC);
    X.Put32(Graphics);
    X.Put32(FTipWindow);
    X.Put32(0);
    X.Finish;
    X.WaitFor(xExpose, FTipWindow, 300, Event);
    FPlace.PutImage(FTipWindow, Graphics, Pixels, W, Rect(0, 0, W, H));
    FTipEnd := GetTickCount64 + TipTime;
  finally
    FreeMem(Pixels);
  end;
end;

procedure TLinuxWindow.HideTipWindow;
begin
  FTipAt := 0;
  FTipEnd := 0;
  if FTipWindow = 0 then
    Exit;
  FPlace.X.Start(xDestroyWindow);
  FPlace.X.Put32(FTipWindow);
  FPlace.X.Finish;
  FTipWindow := 0;
end;

procedure TLinuxWindow.Post(ATask: TLMXTask);
begin
  FPlace.Wait(FHandle, False, ATask);
end;

procedure TLinuxWindow.PostClose;
begin
  FPlace.Wait(FHandle, True, ltRelease);
end;

procedure TLinuxWindow.Send(ATask: TLMXTask);
var
  Place: TLinuxPlatform;
begin
  Place := FPlace;
  try
    FOwner.WindowTask(ATask);
  except
    on E: Exception do
      Place.Failed(E);
  end;
end;

{ TLinuxPlatform }

constructor TLinuxPlatform.Create;
begin
  inherited Create;
  FWindows := TFPList.Create;
  FScale := 1;
end;

destructor TLinuxPlatform.Destroy;
begin
  FWindows.Free;
  FX.Free;
  inherited Destroy;
end;

{ A conversa só começa quando o programa precisa de uma janela }
function TLinuxPlatform.GetX: TX11;
begin
  if FX = nil then
  begin
    FX := TX11.Create;
    FProtocols := FX.Atom('WM_PROTOCOLS');
    FDelete := FX.Atom('WM_DELETE_WINDOW');
    FPing := FX.Atom('_NET_WM_PING');
    FNetName := FX.Atom('_NET_WM_NAME');
    FUtf8 := FX.Atom('UTF8_STRING');
    FChangeState := FX.Atom('WM_CHANGE_STATE');
    FNetState := FX.Atom('_NET_WM_STATE');
    FModal := FX.Atom('_NET_WM_STATE_MODAL');
    FNetType := FX.Atom('_NET_WM_WINDOW_TYPE');
    FTypeDialog := FX.Atom('_NET_WM_WINDOW_TYPE_DIALOG');
    FClipboard := FX.Atom('CLIPBOARD');
    FTargets := FX.Atom('TARGETS');
    FPlain := FX.Atom('text/plain;charset=utf-8');
    FTextAtom := FX.Atom('TEXT');
    FIncr := FX.Atom('INCR');
    FPaste := FX.Atom('LMX_PASTE');
    FHelper := FX.NewId;
    FX.Start(xCreateWindow, 0);
    FX.Put32(FHelper);
    FX.Put32(FX.Root);
    FX.Put16(-10);
    FX.Put16(-10);
    FX.Put16(1);
    FX.Put16(1);
    FX.Put16(0);
    FX.Put16(2);  // só recebe eventos
    FX.Put32(0);
    FX.Put32($800);
    FX.Put32($400000);
    FX.Finish;
    ReadScale;
    ReadKeys;
  end;
  Result := FX;
end;

{ A escala das letras que a pessoa escolheu: "Xft.dpi:  144" }
procedure TLinuxPlatform.ReadScale;
var
  Lines: TStringList;
  Kind: Cardinal;
  I: Integer;
  Value: Double;
  Dot: TFormatSettings;
begin
  Lines := TStringList.Create;
  try
    Lines.Text := FX.GetProperty(FX.Root, aResourceManager, False, Kind);
    Dot := DefaultFormatSettings;
    Dot.DecimalSeparator := '.';
    for I := 0 to Lines.Count - 1 do
      if (Pos('Xft.dpi:', Lines[I]) = 1)
        and TryStrToFloat(Trim(Copy(Lines[I], 9, MaxInt)), Value, Dot) then
        FScale := EnsureRange(Round(Value), 96, 384) / 96;
  finally
    Lines.Free;
  end;
end;

procedure TLinuxPlatform.ReadKeys;
var
  Answer: TX11Event;
  Extra: TBytes;
begin
  FX.Start(xGetKeyboardMapping);
  FX.Put8(FX.FirstKey);
  FX.Put8(FX.LastKey - FX.FirstKey + 1);
  FX.Finish;
  FKeys := nil;
  if not FX.Reply(Answer, Extra) or (Length(Extra) = 0) then
    Exit;
  FKeyWidth := Answer.Bytes[1];
  SetLength(FKeys, Length(Extra) div 4);
  Move(Extra[0], FKeys[0], Length(FKeys) * 4);
end;

{ Os ponteiros vêm da fonte "cursor", que todo servidor tem }
function TLinuxPlatform.CursorFor(ACursor: TCursor): Cardinal;
var
  Shape: Integer;
  Blank: Cardinal;
begin
  Result := FCursors[ACursor];
  if Result <> 0 then
    Exit;
  Result := FX.NewId;
  FCursors[ACursor] := Result;
  if ACursor = crNone then
  begin
    // Um ponteiro sem nenhum ponto
    Blank := FX.NewId;
    FX.Start(xCreatePixmap, 1);
    FX.Put32(Blank);
    FX.Put32(FX.Root);
    FX.Put16(1);
    FX.Put16(1);
    FX.Finish;
    FX.Start(xCreateCursor);
    FX.Put32(Result);
    FX.Put32(Blank);
    FX.Put32(Blank);
    FX.Put32(0);
    FX.Put32(0);
    FX.Put32(0);
    FX.Put32(0);
    FX.Finish;
    Exit;
  end;
  if FCursorFont = 0 then
  begin
    FCursorFont := FX.NewId;
    FX.Start(xOpenFont);
    FX.Put32(FCursorFont);
    FX.Put16(6);
    FX.Put16(0);
    FX.PutText('cursor');
    FX.Finish;
  end;
  case ACursor of
    crCross: Shape := 34;
    crIBeam: Shape := 152;
    crSizeNESW, crSizeNE, crSizeSW: Shape := 12;
    crSizeNWSE, crSizeNW, crSizeSE: Shape := 14;
    crSizeNS, crSizeN, crSizeS, crVSplit: Shape := 116;
    crSizeWE, crSizeW, crSizeE, crHSplit: Shape := 108;
    crSizeAll: Shape := 52;
    crUpArrow: Shape := 114;
    crHourGlass, crSQLWait, crAppStart: Shape := 150;
    crNo, crNoDrop: Shape := 24;
    crHelp: Shape := 92;
    crHandPoint: Shape := 60;
  else
    Shape := 68;
  end;
  FX.Start(xCreateGlyphCursor);
  FX.Put32(Result);
  FX.Put32(FCursorFont);
  FX.Put32(FCursorFont);
  FX.Put16(Shape);
  FX.Put16(Shape + 1);
  // Preto, com a borda branca
  FX.Put16(0);
  FX.Put16(0);
  FX.Put16(0);
  FX.Put16($FFFF);
  FX.Put16($FFFF);
  FX.Put16($FFFF);
  FX.Finish;
end;

function TLinuxPlatform.Find(AWindow: Cardinal): TLinuxWindow;
var
  I: Integer;
begin
  for I := 0 to FWindows.Count - 1 do
  begin
    Result := TLinuxWindow(FWindows[I]);
    if Result.FHandle = AWindow then
      Exit;
  end;
  Result := nil;
end;

{ Manda o pedaço AArea de uma imagem com AWidth pontos por linha, em faixas que cabem em um pedido }
procedure TLinuxPlatform.PutImage(AWindow, AGraphics: Cardinal; ABits: Pointer; AWidth: Integer;
  const AArea: TRect);
var
  W, Rows, Y, Count, I: Integer;
begin
  W := AArea.Right - AArea.Left;
  Rows := Max((X.MaxRequest - 24) div (W * 4), 1);
  Y := AArea.Top;
  while Y < AArea.Bottom do
  begin
    Count := Min(Rows, AArea.Bottom - Y);
    X.Start(xPutImage, 2);
    X.Put32(AWindow);
    X.Put32(AGraphics);
    X.Put16(W);
    X.Put16(Count);
    X.Put16(AArea.Left);
    X.Put16(Y);
    X.Put8(0);
    X.Put8(X.Depth);
    X.Put16(0);
    for I := 0 to Count - 1 do
      X.PutBytes(PCardinal(ABits)[(Y + I) * AWidth + AArea.Left], W * 4);
    X.Finish;
    Inc(Y, Count);
  end;
  X.Flush;
end;

{ O símbolo da tecla com o Shift, o AltGr e o Caps Lock de AState }
function TLinuxPlatform.KeySymbol(ACode: Byte; AState: Word): Cardinal;
var
  At_, Group: Integer;
  Shift: Boolean;

  function Level(ALevel: Integer): Cardinal;
  begin
    Result := 0;
    if ALevel < FKeyWidth then
      Result := FKeys[At_ + ALevel];
  end;

  function IsLetter(ASymbol: Cardinal): Boolean;
  begin
    Result := (ASymbol >= Ord('a')) and (ASymbol <= Ord('z'))
      or (ASymbol >= $E0) and (ASymbol <= $FE) and (ASymbol <> $F7);
  end;

begin
  At_ := (ACode - FX.FirstKey) * FKeyWidth;
  if (ACode < FX.FirstKey) or (At_ + FKeyWidth > Length(FKeys)) then
    Exit(0);
  Group := (AState shr 13 and 1) * 2;
  if Level(Group) = 0 then
    Group := 0;
  Shift := AState and msShift <> 0;
  Result := Level(Group + 1);
  // No teclado numérico, quem escolhe é o Num Lock
  if (Result >= $FF80) and (Result <= $FFB9) then
  begin
    if (AState and msNumLock <> 0) = Shift then
      Result := Level(Group);
    Exit;
  end;
  if AState and msAltGr <> 0 then
  begin
    Result := Level(4 + Group + Ord(Shift));
    if Result <> 0 then
      Exit;
  end;
  Result := Level(Group);
  if IsLetter(Result) and (AState and msLock <> 0) then
    Shift := not Shift;
  if not Shift then
    Exit;
  if Level(Group + 1) <> 0 then
    Result := Level(Group + 1)
  else if IsLetter(Result) then
    Dec(Result, 32);
end;

{ A letra de um símbolo, ou 0. Os que vêm do Unicode trazem o número dele }
function SymbolText(ASymbol: Cardinal): Cardinal;
begin
  case ASymbol of
    $20..$7E, $A0..$FF: Result := ASymbol;
    $20AC: Result := $20AC;
    $13BC: Result := $152;
    $13BD: Result := $153;
    $13BE: Result := $178;
    $FFAA..$FFAF, $FFB0..$FFB9: Result := ASymbol - $FF80;
    $FFBD: Result := Ord('=');
  else
    Result := 0;
    if ASymbol and $FF000000 = $01000000 then
      Result := ASymbol and $FFFFFF;
  end;
end;

{ A tecla, com o número do Windows }
function SymbolKey(ASymbol: Cardinal): Word;
const
  Marks: array[0..13] of record
    Symbol: Char;
    Key: Byte;
  end = ((Symbol: ';'; Key: $BA), (Symbol: '='; Key: $BB), (Symbol: ','; Key: $BC), (Symbol: '-'; Key: $BD),
    (Symbol: '.'; Key: $BE), (Symbol: '/'; Key: $BF), (Symbol: '`'; Key: $C0), (Symbol: '['; Key: $DB),
    (Symbol: '\'; Key: $DC), (Symbol: ']'; Key: $DD), (Symbol: ''''; Key: $DE), (Symbol: '+'; Key: $BB),
    (Symbol: '<'; Key: $E2), (Symbol: '*'; Key: $DD));
var
  I: Integer;
begin
  Result := 0;
  case ASymbol of
    $20, $30..$39, $41..$5A: Result := ASymbol;
    $61..$7A: Result := ASymbol - 32;
    $FF08: Result := VK_BACK;
    $FF09, $FE20: Result := VK_TAB;
    $FF0D, $FF8D: Result := VK_RETURN;
    $FF13: Result := VK_PAUSE;
    $FF14: Result := VK_SCROLL;
    $FF1B: Result := VK_ESCAPE;
    $FF50, $FF95: Result := VK_HOME;
    $FF51, $FF96: Result := VK_LEFT;
    $FF52, $FF97: Result := VK_UP;
    $FF53, $FF98: Result := VK_RIGHT;
    $FF54, $FF99: Result := VK_DOWN;
    $FF55, $FF9A: Result := VK_PRIOR;
    $FF56, $FF9B: Result := VK_NEXT;
    $FF57, $FF9C: Result := VK_END;
    $FF63, $FF9E: Result := VK_INSERT;
    $FFFF, $FF9F: Result := VK_DELETE;
    $FF67: Result := VK_APPS;
    $FF7F: Result := VK_NUMLOCK;
    $FFAA: Result := VK_MULTIPLY;
    $FFAB: Result := VK_ADD;
    $FFAC: Result := VK_SEPARATOR;
    $FFAD: Result := VK_SUBTRACT;
    $FFAE: Result := VK_DECIMAL;
    $FFAF: Result := VK_DIVIDE;
    $FFB0..$FFB9: Result := VK_NUMPAD0 + ASymbol - $FFB0;
    $FFBE..$FFC9: Result := VK_F1 + ASymbol - $FFBE;
    $FFE1, $FFE2: Result := VK_SHIFT;
    $FFE3, $FFE4: Result := VK_CONTROL;
    $FFE5: Result := VK_CAPITAL;
    $FFE9, $FFEA: Result := VK_MENU;
    $FFEB: Result := VK_LWIN;
    $FFEC: Result := VK_RWIN;
    $FF61: Result := VK_SNAPSHOT;
  else
    for I := 0 to High(Marks) do
      if ASymbol = Ord(Marks[I].Symbol) then
        Exit(Marks[I].Key);
    // O Ç e os acentos dos teclados do Brasil e de Portugal
    case ASymbol of
      $E7, $C7: Result := $BA;
      $FE51: Result := $DB;
      $FE53: Result := $DE;
    end;
  end;
end;

function LMXCompose(ADead, ALetter: Cardinal): UnicodeString;
type
  TMark = record
    Dead, Alone: Cardinal;
    From, Into: UnicodeString;
  end;
const
  Marks: array[0..8] of TMark = (
    (Dead: $FE50; Alone: $60; From: 'aeiouAEIOUnN';
      Into: #$E0#$E8#$EC#$F2#$F9#$C0#$C8#$CC#$D2#$D9#$1F9#$1F8),
    // Com o C sai o Ç, como nos teclados do Brasil
    (Dead: $FE51; Alone: $B4; From: 'aeiouyAEIOUYcCnNsSzZ';
      Into: #$E1#$E9#$ED#$F3#$FA#$FD#$C1#$C9#$CD#$D3#$DA#$DD#$E7#$C7#$144#$143#$15B#$15A#$17A#$179),
    (Dead: $FE52; Alone: $5E; From: 'aeiouAEIOU'; Into: #$E2#$EA#$EE#$F4#$FB#$C2#$CA#$CE#$D4#$DB),
    (Dead: $FE53; Alone: $7E; From: 'aonAONiuIU'; Into: #$E3#$F5#$F1#$C3#$D5#$D1#$129#$169#$128#$168),
    (Dead: $FE57; Alone: $A8; From: 'aeiouyAEIOU'; Into: #$E4#$EB#$EF#$F6#$FC#$FF#$C4#$CB#$CF#$D6#$DC),
    (Dead: $FE58; Alone: $B0; From: 'aAuU'; Into: #$E5#$C5#$16F#$16E),
    (Dead: $FE5A; Alone: $2C7; From: 'cCsSzZrReEnN';
      Into: #$10D#$10C#$161#$160#$17E#$17D#$159#$158#$11B#$11A#$148#$147),
    (Dead: $FE5B; Alone: $B8; From: 'cCsS'; Into: #$E7#$C7#$15F#$15E),
    (Dead: $FE5C; Alone: $2DB; From: 'aAeE'; Into: #$105#$104#$119#$118));
var
  I, At_: Integer;
begin
  for I := 0 to High(Marks) do
    if Marks[I].Dead = ADead then
    begin
      At_ := Pos(WideChar(ALetter), Marks[I].From);
      if At_ > 0 then
        Exit(Marks[I].Into[At_]);
      Result := WideChar(Marks[I].Alone);
      // Com o espaço, só o acento
      if ALetter <> $20 then
        Result := Result + WideChar(ALetter);
      Exit;
    end;
  Result := WideChar(ALetter);
end;

function IsDead(ASymbol: Cardinal): Boolean;
begin
  Result := (ASymbol >= $FE50) and (ASymbol <= $FE5C);
end;

procedure TLinuxPlatform.KeyPress(AWindow: TLinuxWindow; const AEvent: TX11Event);
var
  Code: Byte;
  State: Word;
  Symbol, Letter: Cardinal;
  Key, Old: Word;
  Text: UnicodeString;
  Shift: TShiftState;
  Repeated: Boolean;
  Window: Cardinal;
begin
  Code := AEvent.Bytes[1];
  State := AEvent.Words[14];
  Window := AWindow.FHandle;
  Repeated := FDown[Code];
  FDown[Code] := True;
  AWindow.HideTipWindow;
  Symbol := KeySymbol(Code, State);
  Key := SymbolKey(Symbol);
  // Com o Shift, o símbolo pode ser outro: vale o da tecla sem ele
  if (Key = 0) or (State and msShift <> 0) and (Symbol < $FF00) then
    Key := SymbolKey(KeySymbol(Code, State and not (msShift or msLock or msAltGr)));
  Shift := ShiftState(State);
  case Key of
    VK_SHIFT: Include(Shift, ssShift);
    VK_CONTROL: Include(Shift, ssCtrl);
    VK_MENU: Include(Shift, ssAlt);
  end;
  if Key <> 0 then
  begin
    Old := Key;
    if not AWindow.FOwner.WindowKeyDown(Key, Shift, (ssAlt in Shift) and not (ssCtrl in Shift), Repeated)
      or (Key <> Old) then
    begin
      FDead := 0;
      Exit;
    end;
    // O evento pode ter fechado a janela
    if Find(Window) <> AWindow then
      Exit;
  end;
  if (ssAlt in Shift) or (Key in [VK_SHIFT, VK_CONTROL, VK_MENU, VK_TAB]) then
    Exit;
  Text := '';
  case Key of
    VK_BACK: Text := #8;
    VK_RETURN: Text := #13;
    VK_ESCAPE: Text := #27;
  else
    if IsDead(Symbol) then
    begin
      // Duas vezes o acento, ou dois diferentes
      if FDead <> 0 then
        Text := LMXCompose(FDead, $20);
      if FDead = Symbol then
        FDead := 0
      else
        FDead := Symbol;
    end
    else
    begin
      Letter := SymbolText(Symbol);
      if (ssCtrl in Shift) and (State and msAltGr = 0) then
      begin
        // Como no Windows: Ctrl+A é 1, e Ctrl+Z é 26
        if (Key >= Ord('A')) and (Key <= Ord('Z')) then
          Text := WideChar(Key - 64);
      end
      else if Letter > $FFFF then
        Text := WideChar($D800 + (Letter - $10000) shr 10) + WideChar($DC00 + (Letter - $10000) and $3FF)
      else if Letter > 0 then
        if FDead <> 0 then
          Text := LMXCompose(FDead, Letter)
        else
          Text := WideChar(Letter);
      if Letter <> 0 then
        FDead := 0;
    end;
  end;
  // Um acento sem letra pode trazer duas: cada uma é um evento
  if (Length(Text) = 2) and (Ord(Text[1]) and $F800 <> $D800) then
  begin
    AWindow.FOwner.WindowText(Text[1]);
    if Find(Window) <> AWindow then
      Exit;
    Delete(Text, 1, 1);
  end;
  if Text <> '' then
    AWindow.FOwner.WindowText(Text);
end;

procedure TLinuxPlatform.KeyRelease(AWindow: TLinuxWindow; const AEvent: TX11Event);
var
  Next: TX11Event;
  Code: Byte;
  Key: Word;
  Shift: TShiftState;
begin
  Code := AEvent.Bytes[1];
  // Uma tecla que continua apertada vem como se fosse solta e apertada no mesmo instante
  if FX.Peek(Next) and (Next.Bytes[0] and $7F = xKeyPress) and (Next.Bytes[1] = Code)
    and (Next.Longs[1] - AEvent.Longs[1] < 2) then
    Exit;
  FDown[Code] := False;
  Key := SymbolKey(KeySymbol(Code, AEvent.Words[14] and msNumLock));
  if Key = 0 then
    Exit;
  Shift := ShiftState(AEvent.Words[14]);
  case Key of
    VK_SHIFT: Exclude(Shift, ssShift);
    VK_CONTROL: Exclude(Shift, ssCtrl);
    VK_MENU: Exclude(Shift, ssAlt);
  end;
  AWindow.FOwner.WindowKeyUp(Key, Shift);
end;

procedure TLinuxPlatform.Button(AWindow: TLinuxWindow; const AEvent: TX11Event; ADown: Boolean);
const
  Actions: array[Boolean] of TLMXMouseAction = (maUp, maDown);
var
  Which, Px, Py: Integer;
  State, Mask: Word;
  Kind: TMouseButton;
  Double: Boolean;
  Shift: TShiftState;
begin
  Which := AEvent.Bytes[1];
  State := AEvent.Words[14];
  Px := AEvent.Shorts[12];
  Py := AEvent.Shorts[13];
  AWindow.HideTipWindow;
  // A roda chega como os botões 4 e 5, e a da horizontal como o 6 e o 7
  if (Which >= 4) and (Which <= 7) then
  begin
    if ADown and (Which <= 5) then
      AWindow.FOwner.WindowWheel(IfThen(Which = 4, 120, -120), ShiftState(State), Px, Py);
    Exit;
  end;
  case Which of
    1: Kind := mbLeft;
    2: Kind := mbMiddle;
    3: Kind := mbRight;
    8: Kind := mbExtra1;
    9: Kind := mbExtra2;
  else
    Exit;
  end;
  // O estado é o de antes do botão
  Mask := 0;
  if Which <= 3 then
    Mask := $80 shl Which;
  if ADown then
    State := State or Mask
  else
    State := State and not Mask;
  Double := False;
  if ADown then
  begin
    Double := (FClickButton = Which) and (AEvent.Longs[1] - FClickTime <= ClickTime)
      and (Abs(Px - FClickX) <= 4) and (Abs(Py - FClickY) <= 4);
    FClickButton := Which;
    if Double then
      FClickButton := 0;
    FClickTime := AEvent.Longs[1];
    FClickX := Px;
    FClickY := Py;
  end;
  Shift := ShiftState(State);
  AWindow.FOwner.WindowMouse(Actions[ADown], Kind, Shift, Double, State and $700 <> 0, Px, Py);
end;

{ Outro programa pediu o texto copiado }
procedure TLinuxPlatform.GiveClipboard(const AEvent: TX11Event);
var
  Target, Place: Cardinal;
  Kinds: array[0..4] of Cardinal;
  Latin: RawByteString;
begin
  Target := AEvent.Longs[5];
  Place := AEvent.Longs[6];
  if Place = 0 then
    Place := Target;
  if not FOwnsClipboard then
    Place := 0
  else if Target = FTargets then
  begin
    Kinds[0] := FTargets;
    Kinds[1] := FUtf8;
    Kinds[2] := FPlain;
    Kinds[3] := FTextAtom;
    Kinds[4] := aString;
    FX.SetProperty(AEvent.Longs[3], Place, aAtom, 32, Kinds, 5);
  end
  else if (Target = FUtf8) or (Target = FPlain) then
    FX.SetText(AEvent.Longs[3], Place, Target, FCopied)
  else if Target = FTextAtom then
    FX.SetText(AEvent.Longs[3], Place, FUtf8, FCopied)
  else if Target = aString then
  begin
    Latin := FCopied;
    SetCodePage(Latin, CP_UTF8, False);
    SetCodePage(Latin, 28591, True);
    FX.SetText(AEvent.Longs[3], Place, aString, Latin);
  end
  else
    Place := 0;
  FX.Start(xSendEvent);
  FX.Put32(AEvent.Longs[3]);
  FX.Put32(0);
  FX.Put8(xSelectionNotify);
  FX.Put8(0);
  FX.Put16(0);
  FX.Put32(AEvent.Longs[1]);
  FX.Put32(AEvent.Longs[3]);
  FX.Put32(AEvent.Longs[4]);
  FX.Put32(Target);
  FX.Put32(Place);
  FX.Put32(0);
  FX.Put32(0);
  FX.Finish;
end;

procedure TLinuxPlatform.Handle(const AEvent: TX11Event);
var
  Code: Byte;
  Window: TLinuxWindow;
  Id: Cardinal;
  Later: TX11Event;
begin
  Code := AEvent.Bytes[0] and $7F;
  case Code of
    xKeyPress..xLeaveNotify: Id := AEvent.Longs[3];
    xSelectionRequest:
    begin
      GiveClipboard(AEvent);
      Exit;
    end;
    xSelectionClear:
    begin
      FOwnsClipboard := False;
      FCopied := '';
      Exit;
    end;
    xMappingNotify:
    begin
      ReadKeys;
      Exit;
    end;
  else
    Id := AEvent.Longs[1];
  end;
  Window := Find(Id);
  if Window = nil then
    Exit;
  // Atrás de um ShowModal, ela só se desenha
  if Window.FStopped then
    case Code of
      xKeyPress..xLeaveNotify, xClientMessage:
        if (Code <> xClientMessage) or (AEvent.Longs[3] = FDelete) then
          Exit;
    end;
  case Code of
    xKeyPress: KeyPress(Window, AEvent);
    xKeyRelease: KeyRelease(Window, AEvent);
    xButtonPress: Button(Window, AEvent, True);
    xButtonRelease: Button(Window, AEvent, False);
    xMotionNotify, xEnterNotify:
    begin
      // De vários movimentos seguidos, basta o último
      if (Code = xMotionNotify) and FX.Peek(Later) and (Later.Bytes[0] and $7F = xMotionNotify)
        and (Later.Longs[3] = Id) and (Later.Words[14] = AEvent.Words[14]) then
        Exit;
      Window.FOwner.WindowMouse(maMove, mbLeft, ShiftState(AEvent.Words[14]), False,
        AEvent.Words[14] and $700 <> 0, AEvent.Shorts[12], AEvent.Shorts[13]);
      if Find(Id) <> Window then
        Exit;
      Window.PointAt(AEvent.Shorts[12], AEvent.Shorts[13]);
      Window.FInside := True;
    end;
    xLeaveNotify:
      // Com um botão apertado, o mouse ainda é da janela
      if AEvent.Words[14] and msButtons = 0 then
      begin
        Window.FInside := False;
        Window.Tip('');
        Window.FOwner.WindowLeave;
      end;
    xFocusIn, xFocusOut:
      // 1 e 2: o teclado só foi emprestado. 5 e acima: é do mouse, e não da janela
      if not (AEvent.Bytes[8] in [1, 2]) and (AEvent.Bytes[1] < 5) and (Window.FActive <> (Code = xFocusIn)) then
      begin
        Window.FActive := Code = xFocusIn;
        FillChar(FDown, SizeOf(FDown), 0);
        FDead := 0;
        Window.FOwner.WindowActive(Window.FActive);
      end;
    xExpose:
      Window.Redraw(Rect(AEvent.Words[4], AEvent.Words[5], AEvent.Words[4] + AEvent.Words[6],
        AEvent.Words[5] + AEvent.Words[7]));
    xConfigureNotify:
      // Antes do último pedido, é um tamanho que já não vale
      if SmallInt(AEvent.Words[1] - Window.FResized) >= 0 then
        Window.Sized(AEvent.Words[10], AEvent.Words[11]);
    xClientMessage:
      if AEvent.Longs[2] = FProtocols then
        if AEvent.Longs[3] = FDelete then
          Window.FOwner.WindowClose
        else if AEvent.Longs[3] = FPing then
          SendClient(FX, FX.Root, $180000, FX.Root, FProtocols, [FPing, AEvent.Longs[4], Id]);
  end;
end;

procedure TLinuxPlatform.Wait(AWindow: Cardinal; AClose: Boolean; ATask: TLMXTask);
begin
  SetLength(FWaiting, Length(FWaiting) + 1);
  FWaiting[High(FWaiting)].Window := AWindow;
  FWaiting[High(FWaiting)].Close := AClose;
  FWaiting[High(FWaiting)].Task := ATask;
end;

procedure TLinuxPlatform.RunWaiting;
var
  First: TWaiting;
  Window: TLinuxWindow;
begin
  First := FWaiting[0];
  Delete(FWaiting, 0, 1);
  Window := Find(First.Window);
  if Window = nil then
    Exit;
  if First.Close then
    Window.FOwner.WindowClose
  else
    Window.FOwner.WindowTask(First.Task);
end;

procedure TLinuxPlatform.Failed(AError: Exception);
begin
  // O Abort desiste sem aviso, como na LCL. Sem o servidor gráfico não há como avisar
  if AError is EAbort then
    Exit;
  if AError is EX11 then
    raise EX11.Create(AError.Message);
  WriteLn(StdErr, 'ERRO ', AError.ClassName, ': ', AError.Message, ' ', BackTraceStrFunc(ExceptAddr));
  ShowMessage(AError.Message);
end;

function TLinuxPlatform.NextEvent: Boolean;
var
  Event: TX11Event;
  Now_, Soon: QWord;
  I: Integer;
  Window, Dirty: TLinuxWindow;

  { Falso: a hora ainda não chegou }
  function Due(var ATime: QWord): Boolean;
  begin
    Result := (ATime <> 0) and (ATime <= Now_);
    if Result then
      ATime := 0
    else if (ATime <> 0) and (ATime < Soon) then
      Soon := ATime;
  end;

begin
  Result := True;
  try
    while True do
    begin
      if FQuit then
      begin
        FQuit := False;
        Exit(False);
      end;
      if Length(FWaiting) > 0 then
      begin
        RunWaiting;
        Exit;
      end;
      Now_ := GetTickCount64;
      Soon := High(QWord);
      Dirty := nil;
      for I := 0 to FWindows.Count - 1 do
      begin
        Window := TLinuxWindow(FWindows[I]);
        if Due(Window.FBlinkAt) then
        begin
          Window.FBlinkAt := Now_ + BlinkTime;
          Window.FOwner.WindowBlink;
          Exit;
        end;
        if Due(Window.FTipAt) then
        begin
          Window.ShowTipWindow;
          Exit;
        end;
        if Due(Window.FTipEnd) then
        begin
          Window.HideTipWindow;
          Exit;
        end;
        if Window.FShown and (Window.FDirty.Right > Window.FDirty.Left)
          and ((Dirty = nil) or (Window.FDirtySince < Dirty.FDirtySince)) then
          Dirty := Window;
      end;
      if (Dirty <> nil) and ((Now_ - Dirty.FDirtySince >= PaintDelay) or not X.Peek(Event)) then
      begin
        Dirty.Paint;
        Exit;
      end;
      if Soon = High(QWord) then
        I := -1
      else
        I := Soon - Now_;
      if Dirty <> nil then
        I := 0;
      if X.Next(Event, I) then
      begin
        Handle(Event);
        Exit;
      end;
    end;
  except
    on E: Exception do
      Failed(E);
  end;
end;

procedure TLinuxPlatform.Quit;
begin
  FQuit := True;
end;

function TLinuxPlatform.NewWindow(AOwner: ILMXWindowOwner): TLMXWindow;
begin
  Result := TLinuxWindow.Create(AOwner);
  TLinuxWindow(Result).FPlace := Self;
end;

function TLinuxPlatform.ActiveWindow: PtrUInt;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to FWindows.Count - 1 do
    if TLinuxWindow(FWindows[I]).FActive then
      Exit(TLinuxWindow(FWindows[I]).FHandle);
end;

procedure TLinuxPlatform.Activate(AWindow: PtrUInt);
var
  Window: TLinuxWindow;
begin
  Window := Find(AWindow);
  if (Window = nil) or not Window.FShown then
    Exit;
  X.Start(xConfigureWindow);
  X.Put32(AWindow);
  X.Put16($40);
  X.Put16(0);
  X.Put32(0);  // na frente das outras
  X.Finish;
  X.Start(xSetInputFocus, 2);
  X.Put32(AWindow);
  X.Put32(0);
  X.Finish;
end;

function TLinuxPlatform.StopWindows: TObject;
var
  I: Integer;
  Window: TLinuxWindow;
begin
  Result := TFPList.Create;
  for I := 0 to FWindows.Count - 1 do
  begin
    Window := TLinuxWindow(FWindows[I]);
    if not Window.FShown or Window.FStopped then
      Continue;
    Window.FStopped := True;
    Window.Tip('');
    // O número, porque a janela pode acabar antes
    TFPList(Result).Add(Pointer(Window.FHandle));
  end;
end;

procedure TLinuxPlatform.ResumeWindows(AStopped: TObject);
var
  I: Integer;
  Window: TLinuxWindow;
begin
  for I := 0 to TFPList(AStopped).Count - 1 do
  begin
    Window := Find(PtrUInt(TFPList(AStopped)[I]));
    if Window <> nil then
      Window.FStopped := False;
  end;
  AStopped.Free;
end;

procedure TLinuxPlatform.CopyText(AWindow: PtrUInt; const AText: UnicodeString);
begin
  FCopied := UTF8Encode(AText);
  FOwnsClipboard := True;
  X.Start(xSetSelectionOwner);
  X.Put32(FHelper);
  X.Put32(FClipboard);
  X.Put32(0);
  X.Finish;
  X.Flush;
end;

function TLinuxPlatform.PasteText: UnicodeString;
var
  Event: TX11Event;
  Text, Part: RawByteString;
  Kind: Cardinal;

  { Falso: quem tem o texto não o dá neste formato }
  function Ask_(ATarget: Cardinal): Boolean;
  begin
    X.Start(xConvertSelection);
    X.Put32(FHelper);
    X.Put32(FClipboard);
    X.Put32(ATarget);
    X.Put32(FPaste);
    X.Put32(0);
    X.Finish;
    Result := X.WaitFor(xSelectionNotify, FHelper, 2000, Event) and (Event.Longs[5] <> 0);
  end;

begin
  Result := '';
  if FOwnsClipboard then
    Exit(UTF8Decode(FCopied));
  if not Ask_(FUtf8) and not Ask_(aString) then
    Exit;
  Text := X.GetProperty(FHelper, FPaste, True, Kind);
  if Kind = FIncr then
  begin
    // Um texto grande vem em pedaços, e o último é vazio
    Text := '';
    while X.WaitFor(xPropertyNotify, FHelper, 2000, Event) do
    begin
      if (Event.Longs[2] <> FPaste) or (Event.Bytes[16] <> 0) then
        Continue;
      Part := X.GetProperty(FHelper, FPaste, True, Kind);
      if Part = '' then
        Break;
      Text := Text + Part;
    end;
  end;
  if Kind = aString then
  begin
    SetCodePage(Text, 28591, False);
    Result := UnicodeString(Text);
  end
  else
    Result := UTF8Decode(Text);
end;

function TLinuxPlatform.Ask(const AText: String; const AButtons: array of String): Integer;
var
  Box: TMessageBox;
  Canvas: ILMXCanvas;
  Dot: array[0..3] of Byte;
  Descent, Widest: Single;
  I: Integer;
  Stopped: TObject;
  Behind: Cardinal;
begin
  // Antes da primeira janela a escala ainda não é conhecida
  GetX;
  Box := TMessageBox.Create(nil);
  Stopped := nil;
  Behind := ActiveWindow;
  if (Behind = 0) and (FWindows.Count > 0) then
    Behind := TLinuxWindow(FWindows[0]).FHandle;
  try
    Canvas := LMXCreateSurface(@Dot[0], 1, 1, 4, 1);
    Box.FLines := LMXBreakText(Canvas, AText, LMXTextFont, 420);
    Canvas.FontHeight(LMXTextFont, Box.FAscent, Descent);
    Box.FLine := Box.FAscent + Descent;
    Widest := Canvas.TextWidth(Title, LMXTextFont);
    for I := 0 to High(Box.FLines) do
      Widest := Max(Widest, Canvas.TextWidth(Box.FLines[I], LMXTextFont));
    Canvas := nil;
    SetLength(Box.FButtons, Length(AButtons));
    for I := 0 to High(AButtons) do
      Box.FButtons[I] := AButtons[I];
    Box.FWidth := Max(Ceil(Widest) + 48, Length(AButtons) * 96 + 40);
    Box.FHeight := Ceil(Length(Box.FLines) * Box.FLine) + 24 + 24 + 52;
    Box.FOver := -1;
    Box.FPressed := -1;
    Box.FAnswer := High(AButtons);
    Box.FWindow := NewWindow(Box);
    Box.FWindow.Open(Title, Round((X.ScreenWidth - Box.FWidth * FScale) / 2),
      Round((X.ScreenHeight - Box.FHeight * FScale) / 3), Behind);
    Box.FWindow.Resize(Round(Box.FWidth * FScale), Round(Box.FHeight * FScale));
    Stopped := StopWindows;
    Box.FWindow.Show;
    while not Box.FDone do
      if not NextEvent then
      begin
        // O programa está terminando
        Quit;
        Break;
      end;
    Result := Box.FAnswer;
  finally
    if Stopped <> nil then
      ResumeWindows(Stopped);
    Box.Free;
    Activate(Behind);
  end;
end;

procedure TLinuxPlatform.ShowMessage(const AText: String);
begin
  Ask(AText, ['OK']);
end;

function TLinuxPlatform.Confirm(AWindow: PtrUInt; const AText: String): Boolean;
begin
  Result := Ask(AText, ['Sim', 'Não']) = 0;
end;

function TLinuxPlatform.ProgramFile: String;
begin
  Result := fpReadLink('/proc/self/exe');
  if Result = '' then
    Result := ParamStr(0);
end;

function TLinuxPlatform.Milliseconds: Double;
var
  Time: TTimeSpec;
begin
  clock_gettime(CLOCK_MONOTONIC, @Time);
  Result := Time.tv_sec * 1000.0 + Time.tv_nsec / 1000000;
end;

{ TMessageBox }

destructor TMessageBox.Destroy;
begin
  FreeAndNil(FWindow);
  inherited Destroy;
end;

{ Os botões ficam embaixo, do lado direito }
function TMessageBox.ButtonRect(AIndex: Integer): TLMXRect;
var
  Left_: Integer;
begin
  Left_ := FWidth - 20 - (Length(FButtons) - AIndex) * 96 + 8;
  Result := LMXRect(Left_, FHeight - 42, Left_ + 88, FHeight - 12);
end;

function TMessageBox.ButtonAt(AX, AY: Integer): Integer;
var
  X, Y: Single;
begin
  X := AX / FWindow.Scale;
  Y := AY / FWindow.Scale;
  for Result := 0 to High(FButtons) do
    with ButtonRect(Result) do
      if (X >= Left) and (X < Right) and (Y >= Top) and (Y < Bottom) then
        Exit;
  Result := -1;
end;

procedure TMessageBox.Answer(AIndex: Integer);
begin
  FAnswer := AIndex;
  FDone := True;
end;

procedure TMessageBox.RedrawAll;
begin
  FWindow.Redraw(Rect(0, 0, FWindow.ClientSize.cx, FWindow.ClientSize.cy));
end;

procedure TMessageBox.WindowPaint(const AArea: TRect);
var
  Canvas: ILMXCanvas;
  I: Integer;
  Fill, Ink: TLMXColor;
  Place: TLMXRect;
begin
  FWindow.NeedBits;
  Canvas := LMXCreateSurface(FWindow.Bits, FWindow.PixelWidth, FWindow.PixelHeight, FWindow.PixelWidth * 4,
    FWindow.Scale);
  Canvas.Clear($FFFFFFFF);
  for I := 0 to High(FLines) do
    Canvas.DrawText(FLines[I], 24, 24 + FAscent + I * FLine, LMXTextFont, LMXTextColor);
  Canvas.FillRound(LMXRect(0, FHeight - 54, FWidth, FHeight), 0, $FFF3F3F3);
  for I := 0 to High(FButtons) do
  begin
    Place := ButtonRect(I);
    Fill := $FFFFFFFF;
    Ink := LMXTextColor;
    if I = FChosen then
    begin
      Fill := LMXAccent;
      Ink := $FFFFFFFF;
    end;
    if I = FPressed then
      Fill := LMXMix(Fill, $FF000000, 0.15)
    else if I = FOver then
      Fill := LMXMix(Fill, $FF808080, 0.15);
    Canvas.FillRound(Place, 5, Fill);
    Canvas.StrokeRound(Place, 5, 1, $FFC8C8C8);
    Canvas.DrawText(FButtons[I], (Place.Left + Place.Right - Canvas.TextWidth(FButtons[I], LMXTextFont)) / 2,
      (Place.Top + Place.Bottom - FLine) / 2 + FAscent, LMXTextFont, Ink);
  end;
end;

procedure TMessageBox.WindowResized; begin end;
procedure TMessageBox.WindowScaled; begin end;
procedure TMessageBox.WindowWheel(ADelta: Integer; AShift: TShiftState; AX, AY: Integer); begin end;
procedure TMessageBox.WindowCancel; begin end;
procedure TMessageBox.WindowText(const AText: UnicodeString); begin end;
procedure TMessageBox.WindowActive(AActive: Boolean); begin end;
procedure TMessageBox.WindowBlink; begin end;
procedure TMessageBox.WindowTask(ATask: TLMXTask); begin end;
procedure TMessageBox.WindowGone; begin end;

procedure TMessageBox.WindowMouse(AAction: TLMXMouseAction; AButton: TMouseButton; AShift: TShiftState;
  ADouble, AHeld: Boolean; AX, AY: Integer);
var
  Old: Integer;
begin
  FOver := ButtonAt(AX, AY);
  if (AAction <> maMove) and (AButton = mbLeft) then
    if AAction = maDown then
      FPressed := FOver
    else
    begin
      Old := FPressed;
      FPressed := -1;
      if (Old >= 0) and (Old = FOver) then
        Answer(Old);
    end;
  RedrawAll;
end;

procedure TMessageBox.WindowLeave;
begin
  FOver := -1;
  RedrawAll;
end;

function TMessageBox.WindowCursor(AX, AY: Integer): TCursor;
begin
  Result := crDefault;
end;

function TMessageBox.WindowKeyDown(var AKey: Word; AShift: TShiftState; ASystem, ARepeated: Boolean): Boolean;
var
  Step: Integer;
begin
  Result := True;
  // O Enter que abriu o aviso ainda pode estar apertado
  if ARepeated then
    Exit;
  case AKey of
    VK_RETURN, VK_SPACE: Answer(FChosen);
    VK_ESCAPE: Answer(High(FButtons));
    VK_TAB, VK_LEFT, VK_RIGHT:
    begin
      Step := 1;
      if (AKey = VK_LEFT) or (AKey = VK_TAB) and (ssShift in AShift) then
        Step := Length(FButtons) - 1;
      FChosen := (FChosen + Step) mod Length(FButtons);
      RedrawAll;
    end;
  end;
end;

function TMessageBox.WindowKeyUp(var AKey: Word; AShift: TShiftState): Boolean;
begin
  Result := True;
end;

procedure TMessageBox.WindowClose;
begin
  Answer(High(FButtons));
end;

{ O tamanho dele não muda }
procedure TMessageBox.WindowLimits(out AMin, AMax: TPoint);
begin
  AMin := Point(Round(FWidth * FWindow.Scale), Round(FHeight * FWindow.Scale));
  AMax := AMin;
end;

function LMXServer: TX11;
begin
  Result := TLinuxPlatform(LMXPlatform).X;
end;

initialization
  LMXPlatform := TLinuxPlatform.Create;
end.
