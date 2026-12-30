unit LmxWindow;

{$mode objfpc}{$H+}

{ A janela do LMX: uma janela do Windows, sem LCL, que desenha a árvore de controles }

interface

uses
  Windows, Messages, Classes, SysUtils, LmxCanvas, LmxControls;

type
  { TLmxWindow }

  TLmxWindow = class(TLmxControl, ILmxHost)
  private
    FHandle: HWND;
    FScale: Single;
    FBits: Pointer;
    FBitmap, FOldBitmap: HBITMAP;
    FMemory: HDC;
    FPixelWidth, FPixelHeight: Integer;
    FSurface: ILmxCanvas;
    FFocused, FHover, FCaptured: TLmxControl;
    FCaretShown: Boolean;
    FSurrogate: WideChar;
    FFrameMs: Double;
    function GetClientWidth: Integer;
    function GetClientHeight: Integer;
    procedure SetClientWidth(AValue: Integer);
    procedure SetClientHeight(AValue: Integer);
    procedure FreeSurface;
    procedure NeedSurface;
    procedure PaintWindow;
    procedure ResizeWindow(AFrame: PRect);
    procedure Mouse(AMessage: UINT; AParam: LPARAM);
    procedure Key(ACode: WPARAM);
    procedure FocusNext(AStep: Integer);
    procedure CollectFocusable(AParent: TLmxControl; AList: TFPList);
    function HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM; out AResult: LRESULT): Boolean;
    // ILmxHost
    procedure Redraw;
    procedure Focus(AControl: TLmxControl);
    function Focused: TLmxControl;
    function CaretShown: Boolean;
    procedure CopyText(const AText: UnicodeString);
    function PasteText: UnicodeString;
    function Measure: ILmxCanvas;
  protected
    procedure Notification(AComponent: TComponent; AOperation: TOperation); override;
    procedure SetCaption(const AValue: String); override;
    function Host: ILmxHost; override;
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    // Lê o formulário (.lfm) com o nome da classe, se o programa tiver um
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure Show;
    procedure FocusControl(AControl: TLmxControl);
    property Handle: HWND read FHandle;
    property Scale: Single read FScale;
    // O último desenho: BGRA, de cima para baixo
    property Bits: Pointer read FBits;
    property PixelWidth: Integer read FPixelWidth;
    property PixelHeight: Integer read FPixelHeight;
    property FrameMs: Double read FFrameMs;
  published
    property Caption;
    property ClientWidth: Integer read GetClientWidth write SetClientWidth stored False;
    property ClientHeight: Integer read GetClientHeight write SetClientHeight stored False;
  end;

{ Atende as janelas até a última fechar }
procedure LmxRun;

implementation

const
  WindowClass = 'LmxWindow';
  CaretTimer = 1;
  WM_DPICHANGED = $02E0;

type
  TGetDpiForWindow = function(AWindow: HWND): UINT; stdcall;

  { Pula o que só existe no TForm, como LCLVersion }
  TSkipper = class
    procedure PropertyNotFound(AReader: TReader; AInstance: TPersistent;
      var APropName: String; AIsPath: Boolean; var AHandled, ASkip: Boolean);
  end;

var
  Registered: Boolean = False;
  Opened: Integer = 0;

procedure TSkipper.PropertyNotFound(AReader: TReader; AInstance: TPersistent;
  var APropName: String; AIsPath: Boolean; var AHandled, ASkip: Boolean);
begin
  if AInstance is TLmxWindow then
  begin
    AHandled := True;
    ASkip := True;
  end;
end;

function WindowProc(AWindow: HWND; AMessage: UINT; AWParam: WPARAM;
  ALParam: LPARAM): LRESULT; stdcall;
var
  Window: TLmxWindow;
begin
  if AMessage = WM_NCCREATE then
    SetWindowLongPtr(AWindow, GWLP_USERDATA,
      LONG_PTR(PCreateStruct(ALParam)^.lpCreateParams));
  Window := TLmxWindow(GetWindowLongPtr(AWindow, GWLP_USERDATA));
  try
    if (Window <> nil) and Window.HandleMessage(AMessage, AWParam, ALParam, Result) then
      Exit;
  except
    // Uma exceção não pode atravessar o Windows: ele fecharia o programa sem aviso
    on E: Exception do
    begin
      if AMessage = WM_PAINT then
        ValidateRect(AWindow, nil);
      if IsConsole then
        WriteLn('ERRO ', E.ClassName, ': ', E.Message, ' ', BackTraceStrFunc(ExceptAddr))
      else
        MessageBoxW(AWindow, PWideChar(UTF8Decode(E.Message)), 'LMX', MB_ICONERROR);
      Exit(0);
    end;
  end;
  Result := DefWindowProcW(AWindow, AMessage, AWParam, ALParam);
end;

procedure RegisterWindow;
var
  Info: TWndClassExW;
begin
  if Registered then
    Exit;
  Info := Default(TWndClassExW);
  Info.cbSize := SizeOf(Info);
  Info.lpfnWndProc := @WindowProc;
  Info.hInstance := HInstance;
  Info.hCursor := LoadCursor(0, IDC_ARROW);
  Info.lpszClassName := WindowClass;
  if RegisterClassExW(Info) = 0 then
    RaiseLastOSError;
  Registered := True;
end;

procedure LmxRun;
var
  Message: TMsg;
begin
  while (Opened > 0) and (GetMessageW(@Message, 0, 0, 0)) do
  begin
    TranslateMessage(Message);
    DispatchMessageW(Message);
  end;
end;

{ TLmxWindow }

constructor TLmxWindow.Create(AOwner: TComponent);
var
  Stream: TResourceStream;
  Reader: TReader;
  Skipper: TSkipper;
begin
  inherited Create(AOwner);
  FScale := 1;
  SetBounds(0, 0, 480, 320);
  if FindResource(HInstance, PChar(UpperCase(ClassName)), RT_RCDATA) = 0 then
    Exit;
  Stream := TResourceStream.Create(HInstance, UpperCase(ClassName), RT_RCDATA);
  Skipper := TSkipper.Create;
  Reader := TReader.Create(Stream, 4096);
  try
    Reader.OnPropertyNotFound := @Skipper.PropertyNotFound;
    Reader.ReadRootComponent(Self);
  finally
    Reader.Free;
    Skipper.Free;
    Stream.Free;
  end;
end;

destructor TLmxWindow.Destroy;
begin
  if FHandle <> 0 then
    DestroyWindow(FHandle);
  FreeSurface;
  inherited Destroy;
end;

procedure TLmxWindow.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if AOperation <> opRemove then
    Exit;
  if AComponent = FFocused then
    FFocused := nil;
  if AComponent = FHover then
    FHover := nil;
  if AComponent = FCaptured then
    FCaptured := nil;
end;

function TLmxWindow.GetClientWidth: Integer;
begin
  Result := Width;
end;

function TLmxWindow.GetClientHeight: Integer;
begin
  Result := Height;
end;

procedure TLmxWindow.SetClientWidth(AValue: Integer);
begin
  Width := AValue;
end;

procedure TLmxWindow.SetClientHeight(AValue: Integer);
begin
  Height := AValue;
end;

procedure TLmxWindow.SetCaption(const AValue: String);
begin
  inherited SetCaption(AValue);
  if FHandle <> 0 then
    SetWindowTextW(FHandle, PWideChar(UTF8Decode(AValue)));
end;

function TLmxWindow.Host: ILmxHost;
begin
  Result := Self;
end;

procedure TLmxWindow.Paint(const ACanvas: ILmxCanvas);
begin
  ACanvas.Clear($FFF3F3F3);
end;

procedure TLmxWindow.Show;
var
  GetDpi: TGetDpiForWindow;
begin
  if FHandle = 0 then
  begin
    RegisterWindow;
    FHandle := CreateWindowExW(0, WindowClass, PWideChar(UTF8Decode(Caption)),
      WS_OVERLAPPEDWINDOW, Integer(CW_USEDEFAULT), Integer(CW_USEDEFAULT), 100, 100, 0, 0,
      HInstance, Self);
    if FHandle = 0 then
      RaiseLastOSError;
    Inc(Opened);
    // Só existe a partir do Windows 10
    Pointer(GetDpi) := GetProcAddress(GetModuleHandle('user32.dll'), 'GetDpiForWindow');
    if GetDpi <> nil then
      FScale := GetDpi(FHandle) / 96;
    ResizeWindow(nil);
    FocusNext(1);
  end;
  ShowWindow(FHandle, SW_SHOWNORMAL);
end;

{ AFrame: o lugar que o Windows sugeriu ao mudar de tela, ou nil }
procedure TLmxWindow.ResizeWindow(AFrame: PRect);
var
  Client, Frame: TRect;
  W, H: Integer;
begin
  GetClientRect(FHandle, Client);
  GetWindowRect(FHandle, Frame);
  // A moldura é o que sobra entre a janela e a área cliente
  W := Round(Width * FScale) + Frame.Right - Frame.Left - Client.Right;
  H := Round(Height * FScale) + Frame.Bottom - Frame.Top - Client.Bottom;
  if AFrame = nil then
    SetWindowPos(FHandle, 0, 0, 0, W, H, SWP_NOMOVE or SWP_NOZORDER or SWP_NOACTIVATE)
  else
    SetWindowPos(FHandle, 0, AFrame^.Left, AFrame^.Top, W, H,
      SWP_NOZORDER or SWP_NOACTIVATE);
  FreeSurface;
  Redraw;
end;

procedure TLmxWindow.FreeSurface;
begin
  FSurface := nil;
  if FMemory = 0 then
    Exit;
  SelectObject(FMemory, FOldBitmap);
  DeleteObject(FBitmap);
  DeleteDC(FMemory);
  FMemory := 0;
  FBits := nil;
end;

procedure TLmxWindow.NeedSurface;
var
  Info: Windows.TBitmapInfo;
  Client: TRect;
begin
  Client := Rect(0, 0, 1, 1);
  if FHandle <> 0 then
    GetClientRect(FHandle, Client);
  if Client.Right < 1 then
    Client.Right := 1;
  if Client.Bottom < 1 then
    Client.Bottom := 1;
  if (FSurface <> nil) and (Client.Right = FPixelWidth) and (Client.Bottom = FPixelHeight) then
    Exit;
  FreeSurface;
  FPixelWidth := Client.Right;
  FPixelHeight := Client.Bottom;
  Info := Default(Windows.TBitmapInfo);
  Info.bmiHeader.biSize := SizeOf(Info.bmiHeader);
  Info.bmiHeader.biWidth := FPixelWidth;
  Info.bmiHeader.biHeight := -FPixelHeight; // de cima para baixo
  Info.bmiHeader.biPlanes := 1;
  Info.bmiHeader.biBitCount := 32;
  FMemory := CreateCompatibleDC(0);
  FBitmap := CreateDIBSection(FMemory, Info, DIB_RGB_COLORS, FBits, 0, 0);
  if FBitmap = 0 then
    RaiseLastOSError;
  FOldBitmap := SelectObject(FMemory, FBitmap);
  FSurface := LmxCreateSurface(FBits, FPixelWidth, FPixelHeight, FPixelWidth * 4, FScale);
end;

procedure TLmxWindow.PaintWindow;
var
  Info: TPaintStruct;
  DC: HDC;
  Frequency, Start, Stop: Int64;
begin
  DC := BeginPaint(FHandle, Info);
  try
    QueryPerformanceFrequency(Frequency);
    QueryPerformanceCounter(Start);
    NeedSurface;
    PaintTree(FSurface);
    BitBlt(DC, 0, 0, FPixelWidth, FPixelHeight, FMemory, 0, 0, SRCCOPY);
    GdiFlush;
    QueryPerformanceCounter(Stop);
    FFrameMs := (Stop - Start) * 1000 / Frequency;
  finally
    EndPaint(FHandle, Info);
  end;
end;

procedure TLmxWindow.Mouse(AMessage: UINT; AParam: LPARAM);
var
  X, Y: Single;
  Hit, Up: TLmxControl;
  Track: TTrackMouseEvent;
begin
  X := SmallInt(LoWord(DWORD(AParam))) / FScale;
  Y := SmallInt(HiWord(DWORD(AParam))) / FScale;
  if FCaptured <> nil then
  begin
    Hit := FCaptured;
    Up := Hit;
    while (Up <> nil) and (Up <> Self) do
    begin
      X := X - Up.Left;
      Y := Y - Up.Top;
      Up := Up.Parent;
    end;
  end
  else
    Hit := ControlAt(X, Y);
  if Hit <> FHover then
  begin
    if FHover <> nil then
      FHover.MouseLeave;
    FHover := Hit;
  end;
  case AMessage of
    WM_LBUTTONDOWN:
    begin
      if Hit.CanFocus then
        Focus(Hit);
      FCaptured := Hit;
      SetCapture(FHandle);
      Hit.MouseDown(X, Y, GetKeyState(VK_SHIFT) < 0);
    end;
    WM_LBUTTONUP:
    begin
      // Antes de soltar: o clique pode fechar a janela
      FCaptured := nil;
      ReleaseCapture;
      Hit.MouseUp(X, Y);
    end;
  else
    Hit.MouseMove(X, Y);
    Track := Default(TTrackMouseEvent);
    Track.cbSize := SizeOf(Track);
    Track.dwFlags := TME_LEAVE;
    Track.hwndTrack := FHandle;
    TrackMouseEvent(Track);
  end;
end;

procedure TLmxWindow.Key(ACode: WPARAM);
var
  Shift, Control: Boolean;

  procedure Send(AKey: TLmxKey);
  begin
    if FFocused <> nil then
      FFocused.KeyDown(AKey, Shift);
  end;

begin
  Shift := GetKeyState(VK_SHIFT) < 0;
  // AltGr chega como Ctrl com Alt, e escreve
  Control := (GetKeyState(VK_CONTROL) < 0) and not (GetKeyState(VK_MENU) < 0);
  case ACode of
    VK_TAB:
      if Shift then
        FocusNext(-1)
      else
        FocusNext(1);
    VK_LEFT: Send(lkLeft);
    VK_RIGHT: Send(lkRight);
    VK_HOME: Send(lkHome);
    VK_END: Send(lkEnd);
    VK_BACK: Send(lkBack);
    VK_DELETE: Send(lkDelete);
    VK_RETURN: Send(lkEnter);
    Ord('A'): if Control then Send(lkAll);
    Ord('C'): if Control then Send(lkCopy);
    Ord('X'): if Control then Send(lkCut);
    Ord('V'): if Control then Send(lkPaste);
  end;
end;

procedure TLmxWindow.CollectFocusable(AParent: TLmxControl; AList: TFPList);
var
  I: Integer;
begin
  for I := 0 to AParent.ChildCount - 1 do
  begin
    if AParent.Children[I].CanFocus then
      AList.Add(AParent.Children[I]);
    CollectFocusable(AParent.Children[I], AList);
  end;
end;

procedure TLmxWindow.FocusNext(AStep: Integer);
var
  List: TFPList;
  I: Integer;
begin
  List := TFPList.Create;
  try
    CollectFocusable(Self, List);
    if List.Count = 0 then
      Exit;
    I := List.IndexOf(FFocused);
    if (I < 0) and (AStep < 0) then
      I := 0;
    Focus(TLmxControl(List[(I + AStep + List.Count) mod List.Count]));
  finally
    List.Free;
  end;
end;

procedure TLmxWindow.FocusControl(AControl: TLmxControl);
begin
  Focus(AControl);
end;

procedure TLmxWindow.Redraw;
begin
  // Qualquer mudança deixa o cursor aceso, para ele não sumir enquanto se digita
  FCaretShown := True;
  if FHandle = 0 then
    Exit;
  SetTimer(FHandle, CaretTimer, 530, nil);
  InvalidateRect(FHandle, nil, False);
end;

procedure TLmxWindow.Focus(AControl: TLmxControl);
begin
  FFocused := AControl;
  Redraw;
end;

function TLmxWindow.Focused: TLmxControl;
begin
  Result := FFocused;
end;

function TLmxWindow.CaretShown: Boolean;
begin
  Result := FCaretShown;
end;

function TLmxWindow.Measure: ILmxCanvas;
begin
  NeedSurface;
  Result := FSurface;
end;

procedure TLmxWindow.CopyText(const AText: UnicodeString);
var
  Memory: HGLOBAL;
  Size: SizeUInt;
begin
  if not OpenClipboard(FHandle) then
    Exit;
  try
    EmptyClipboard;
    Size := (Length(AText) + 1) * SizeOf(WideChar);
    Memory := GlobalAlloc(GMEM_MOVEABLE, Size);
    if Memory = 0 then
      Exit;
    Move(PWideChar(AText)^, GlobalLock(Memory)^, Size);
    GlobalUnlock(Memory);
    if SetClipboardData(CF_UNICODETEXT, Memory) = 0 then
      GlobalFree(Memory);
  finally
    CloseClipboard;
  end;
end;

function TLmxWindow.PasteText: UnicodeString;
var
  Memory: HGLOBAL;
begin
  Result := '';
  if not OpenClipboard(FHandle) then
    Exit;
  try
    Memory := GetClipboardData(CF_UNICODETEXT);
    if Memory = 0 then
      Exit;
    Result := PWideChar(GlobalLock(Memory));
    GlobalUnlock(Memory);
  finally
    CloseClipboard;
  end;
end;

function TLmxWindow.HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM;
  out AResult: LRESULT): Boolean;
var
  Typed: UnicodeString;
begin
  Result := True;
  AResult := 0;
  case AMessage of
    WM_PAINT: PaintWindow;
    WM_ERASEBKGND: AResult := 1;
    WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP: Mouse(AMessage, ALParam);
    WM_MOUSELEAVE:
      if FHover <> nil then
      begin
        FHover.MouseLeave;
        FHover := nil;
      end;
    WM_KEYDOWN: Key(AWParam);
    WM_CHAR:
    begin
      // Abaixo de 32 são os atalhos, que já vieram em WM_KEYDOWN
      if (AWParam < 32) or (AWParam = 127) or (FFocused = nil) then
        Exit;
      if (AWParam >= $D800) and (AWParam <= $DBFF) then
      begin
        FSurrogate := WideChar(AWParam);
        Exit;
      end;
      Typed := WideChar(AWParam);
      if (AWParam >= $DC00) and (AWParam <= $DFFF) then
        Typed := FSurrogate + Typed;
      FFocused.KeyText(Typed);
    end;
    WM_TIMER:
    begin
      FCaretShown := not FCaretShown;
      InvalidateRect(FHandle, nil, False);
    end;
    WM_SIZE: InvalidateRect(FHandle, nil, False);
    WM_DPICHANGED:
    begin
      FScale := LoWord(DWORD(AWParam)) / 96;
      ResizeWindow(PRect(ALParam));
    end;
    WM_DESTROY:
    begin
      KillTimer(FHandle, CaretTimer);
      FHandle := 0;
      Dec(Opened);
      if Opened = 0 then
        PostQuitMessage(0);
    end;
  else
    Result := False;
  end;
end;

end.
