unit LmxForms;

{$mode objfpc}{$H+}
// As mensagens do Windows trazem números que não cabem, de propósito
{$R-}{$Q-}

{
  A janela e o programa do LMX, sem LCL. TLmxForm é uma janela do Windows que desenha a árvore
  de controles; Application a cria, mostra a primeira e atende as mensagens.
}

interface

uses
  Windows, Messages, Classes, SysUtils, LmxCanvas, LmxCanvasSkia, LmxControls;

type
  { TLmxForm }

  TLmxForm = class(TLmxControl, ILmxHost)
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
    FWheel: Integer;
    FFrameMs: Double;
    FOnCreate, FOnShow, FOnDestroy: TNotifyEvent;
    function GetClientWidth: Integer;
    function GetClientHeight: Integer;
    procedure SetClientWidth(AValue: Integer);
    procedure SetClientHeight(AValue: Integer);
    procedure FreeSurface;
    procedure NeedSurface;
    procedure PaintWindow;
    procedure ResizeWindow(AFrame: PRect);
    procedure Mouse(AMessage: UINT; AParam: LPARAM);
    procedure Wheel(ADelta: Integer; AParam: LPARAM);
    function SetPointer: Boolean;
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
    function Confirm(const AText: String): Boolean;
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
    procedure Hide;
    // Fecha: a principal encerra o programa, as outras só se escondem
    procedure Close;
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
    property OnCreate: TNotifyEvent read FOnCreate write FOnCreate;
    property OnShow: TNotifyEvent read FOnShow write FOnShow;
    property OnDestroy: TNotifyEvent read FOnDestroy write FOnDestroy;
  end;

  TLmxFormClass = class of TLmxForm;

  { TLmxApplication }

  TLmxApplication = class(TComponent)
  private
    FMainForm: TLmxForm;
    FTitle: String;
  protected
    procedure Notification(AComponent: TComponent; AOperation: TOperation); override;
  public
    procedure Initialize;
    // A primeira é a principal
    // Um formulário ou um data module
    procedure CreateForm(AClass: TComponentClass; out AForm);
    procedure Run;
    procedure Terminate;
    property MainForm: TLmxForm read FMainForm;
    property Title: String read FTitle write FTitle;
  end;

var
  Application: TLmxApplication;

procedure ShowMessage(const AText: String);

implementation

const
  WindowClass = 'LmxForm';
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

procedure TSkipper.PropertyNotFound(AReader: TReader; AInstance: TPersistent;
  var APropName: String; AIsPath: Boolean; var AHandled, ASkip: Boolean);
begin
  if AInstance is TLmxForm then
  begin
    AHandled := True;
    ASkip := True;
  end;
end;

function WindowProc(AWindow: HWND; AMessage: UINT; AWParam: WPARAM;
  ALParam: LPARAM): LRESULT; stdcall;
var
  Window: TLmxForm;
begin
  if AMessage = WM_NCCREATE then
    SetWindowLongPtr(AWindow, GWLP_USERDATA,
      LONG_PTR(PCreateStruct(ALParam)^.lpCreateParams));
  Window := TLmxForm(GetWindowLongPtr(AWindow, GWLP_USERDATA));
  try
    if (Window <> nil) and Window.HandleMessage(AMessage, AWParam, ALParam, Result) then
      Exit;
  except
    // Uma exceção não pode atravessar o Windows: ele fecharia o programa sem aviso
    on E: Exception do
    begin
      if AMessage = WM_PAINT then
        ValidateRect(AWindow, nil);
      // O Abort desiste sem aviso, como na LCL
      if E is EAbort then
        Exit(0);
      if IsConsole then
        WriteLn('ERRO ', E.ClassName, ': ', E.Message, ' ', BackTraceStrFunc(ExceptAddr))
      else
        MessageBoxW(AWindow, PWideChar(UTF8Decode(E.Message)),
          PWideChar(UTF8Decode(Application.Title)), MB_ICONERROR);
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

procedure ShowMessage(const AText: String);
begin
  MessageBoxW(GetActiveWindow, PWideChar(UTF8Decode(AText)),
    PWideChar(UTF8Decode(Application.Title)), MB_OK);
end;

{ TLmxApplication }

procedure TLmxApplication.Initialize;
begin
  if FTitle = '' then
    FTitle := ChangeFileExt(ExtractFileName(ParamStr(0)), '');
end;

procedure TLmxApplication.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if (AOperation = opRemove) and (AComponent = FMainForm) then
    FMainForm := nil;
end;

procedure TLmxApplication.CreateForm(AClass: TComponentClass; out AForm);
var
  Form: TComponent;
begin
  // A variável já vale durante o OnCreate
  Form := TComponent(AClass.NewInstance);
  TComponent(AForm) := Form;
  try
    Form.Create(Self);
  except
    TComponent(AForm) := nil;
    raise;
  end;
  if (FMainForm = nil) and (Form is TLmxForm) then
    FMainForm := TLmxForm(Form);
end;

procedure TLmxApplication.Run;
var
  Message: TMsg;
begin
  if FMainForm = nil then
    Exit;
  FMainForm.Show;
  while Integer(GetMessageW(@Message, 0, 0, 0)) > 0 do
  begin
    TranslateMessage(Message);
    DispatchMessageW(Message);
  end;
end;

procedure TLmxApplication.Terminate;
begin
  PostQuitMessage(0);
end;

{ TLmxForm }

constructor TLmxForm.Create(AOwner: TComponent);
var
  Stream: TResourceStream;
  Reader: TReader;
  Skipper: TSkipper;
begin
  inherited Create(AOwner);
  FScale := 1;
  SetBounds(300, 200, 480, 320);
  if FindResource(HInstance, PChar(UpperCase(ClassName)), RT_RCDATA) = 0 then
  begin
    if Assigned(FOnCreate) then
      FOnCreate(Self);
    Exit;
  end;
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
  if Assigned(FOnCreate) then
    FOnCreate(Self);
end;

destructor TLmxForm.Destroy;
begin
  if Assigned(FOnDestroy) then
    FOnDestroy(Self);
  if FHandle <> 0 then
    DestroyWindow(FHandle);
  FreeSurface;
  inherited Destroy;
end;

procedure TLmxForm.Notification(AComponent: TComponent; AOperation: TOperation);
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

function TLmxForm.GetClientWidth: Integer;
begin
  Result := Width;
end;

function TLmxForm.GetClientHeight: Integer;
begin
  Result := Height;
end;

procedure TLmxForm.SetClientWidth(AValue: Integer);
begin
  Width := AValue;
end;

procedure TLmxForm.SetClientHeight(AValue: Integer);
begin
  Height := AValue;
end;

procedure TLmxForm.SetCaption(const AValue: String);
begin
  inherited SetCaption(AValue);
  if FHandle <> 0 then
    SetWindowTextW(FHandle, PWideChar(UTF8Decode(AValue)));
end;

function TLmxForm.Host: ILmxHost;
begin
  Result := Self;
end;

procedure TLmxForm.Paint(const ACanvas: ILmxCanvas);
begin
  ACanvas.Clear($FFF3F3F3);
end;

procedure TLmxForm.Show;
var
  GetDpi: TGetDpiForWindow;
begin
  if FHandle = 0 then
  begin
    RegisterWindow;
    FHandle := CreateWindowExW(0, WindowClass, PWideChar(UTF8Decode(Caption)),
      WS_OVERLAPPEDWINDOW, Left, Top, 100, 100, 0, 0,
      HInstance, Self);
    if FHandle = 0 then
      RaiseLastOSError;
    // Só existe a partir do Windows 10
    Pointer(GetDpi) := GetProcAddress(GetModuleHandle('user32.dll'), 'GetDpiForWindow');
    if GetDpi <> nil then
      FScale := GetDpi(FHandle) / 96;
    ResizeWindow(nil);
    FocusNext(1);
  end;
  if Assigned(FOnShow) then
    FOnShow(Self);
  ShowWindow(FHandle, SW_SHOWNORMAL);
end;

procedure TLmxForm.Hide;
begin
  if FHandle <> 0 then
    ShowWindow(FHandle, SW_HIDE);
end;

procedure TLmxForm.Close;
begin
  if FHandle <> 0 then
    PostMessageW(FHandle, WM_CLOSE, 0, 0);
end;

{ AFrame: o lugar que o Windows sugeriu ao mudar de tela, ou nil }
procedure TLmxForm.ResizeWindow(AFrame: PRect);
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

procedure TLmxForm.FreeSurface;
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

procedure TLmxForm.NeedSurface;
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

procedure TLmxForm.PaintWindow;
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

procedure TLmxForm.Mouse(AMessage: UINT; AParam: LPARAM);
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
    FHover.FreeNotification(Self);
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

{ A roda vai para quem está debaixo do mouse, e não para quem tem o foco }
procedure TLmxForm.Wheel(ADelta: Integer; AParam: LPARAM);
var
  P: TPoint;
  X, Y: Single;
  Hit: TLmxControl;
  Steps: Integer;
begin
  // Há mouses e touchpads que mandam um pedaço do passo de cada vez
  if (FWheel > 0) <> (ADelta > 0) then
    FWheel := 0;
  Inc(FWheel, ADelta);
  Steps := FWheel div WHEEL_DELTA;
  Dec(FWheel, Steps * WHEEL_DELTA);
  if Steps = 0 then
    Exit;
  P.X := SmallInt(LoWord(DWORD(AParam)));
  P.Y := SmallInt(HiWord(DWORD(AParam)));
  ScreenToClient(FHandle, P);
  X := P.X / FScale;
  Y := P.Y / FScale;
  Hit := ControlAt(X, Y);
  while (Hit <> nil) and not Hit.MouseWheel(-Steps) do
    Hit := Hit.Parent;
end;

function TLmxForm.SetPointer: Boolean;
var
  P: TPoint;
  X, Y: Single;
  Hit: TLmxControl;
begin
  GetCursorPos(P);
  ScreenToClient(FHandle, P);
  X := P.X / FScale;
  Y := P.Y / FScale;
  Hit := ControlAt(X, Y);
  Result := Hit.CursorAt(X, Y) = lcSizeWE;
  if Result then
    SetCursor(LoadCursor(0, IDC_SIZEWE));
end;

procedure TLmxForm.Key(ACode: WPARAM);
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
      if (FFocused <> nil) and FFocused.KeyTab(Shift) then
        Exit
      else if Shift then
        FocusNext(-1)
      else
        FocusNext(1);
    VK_LEFT: Send(lkLeft);
    VK_RIGHT: Send(lkRight);
    VK_UP: Send(lkUp);
    VK_DOWN: Send(lkDown);
    VK_PRIOR: Send(lkPageUp);
    VK_NEXT: Send(lkPageDown);
    VK_HOME: if Control then Send(lkFirst) else Send(lkHome);
    VK_END: if Control then Send(lkLast) else Send(lkEnd);
    VK_BACK: Send(lkBack);
    VK_DELETE: if Control then Send(lkDeleteRow) else Send(lkDelete);
    VK_INSERT: if not Control and not Shift then Send(lkInsert);
    VK_ESCAPE: Send(lkEscape);
    VK_F2: Send(lkF2);
    VK_RETURN: Send(lkEnter);
    Ord('A'): if Control then Send(lkAll);
    Ord('C'): if Control then Send(lkCopy);
    Ord('X'): if Control then Send(lkCut);
    Ord('V'): if Control then Send(lkPaste);
  end;
end;

procedure TLmxForm.CollectFocusable(AParent: TLmxControl; AList: TFPList);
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

procedure TLmxForm.FocusNext(AStep: Integer);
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

procedure TLmxForm.FocusControl(AControl: TLmxControl);
begin
  Focus(AControl);
end;

procedure TLmxForm.Redraw;
begin
  // Qualquer mudança deixa o cursor aceso, para ele não sumir enquanto se digita
  FCaretShown := True;
  if FHandle = 0 then
    Exit;
  SetTimer(FHandle, CaretTimer, 530, nil);
  InvalidateRect(FHandle, nil, False);
end;

procedure TLmxForm.Focus(AControl: TLmxControl);
begin
  if (FFocused <> nil) and (FFocused <> AControl) then
    FFocused.FocusLeft;
  FFocused := AControl;
  // O controle pode ser de outro dono, e sair sem o formulário saber
  if AControl <> nil then
    AControl.FreeNotification(Self);
  Redraw;
end;

function TLmxForm.Focused: TLmxControl;
begin
  Result := FFocused;
end;

function TLmxForm.CaretShown: Boolean;
begin
  Result := FCaretShown;
end;

function TLmxForm.Measure: ILmxCanvas;
begin
  NeedSurface;
  Result := FSurface;
end;

procedure TLmxForm.CopyText(const AText: UnicodeString);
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

function TLmxForm.PasteText: UnicodeString;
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

function TLmxForm.Confirm(const AText: String): Boolean;
begin
  Result := MessageBoxW(FHandle, PWideChar(UTF8Decode(AText)), PWideChar(UTF8Decode(Application.Title)),
    MB_YESNO or MB_ICONQUESTION) = IDYES;
end;

function TLmxForm.HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM;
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
    WM_MOUSEWHEEL: Wheel(SmallInt(HiWord(DWORD(AWParam))), ALParam);
    WM_SETCURSOR:
      if (LoWord(DWORD(ALParam)) = HTCLIENT) and SetPointer then
        AResult := 1
      else
        Result := False;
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
    WM_CLOSE:
      if Self = Application.MainForm then
        Result := False
      else
        Hide;
    WM_DESTROY:
    begin
      KillTimer(FHandle, CaretTimer);
      FHandle := 0;
      if Self = Application.MainForm then
        PostQuitMessage(0);
    end;
  else
    Result := False;
  end;
end;

{ O DataModule1 de "DataSet = DataModule1.CDQuery1", no .lfm de um formulário }
function FindRoot(const AName: String): TComponent;
begin
  Result := nil;
  if Application <> nil then
    Result := Application.FindComponent(AName);
end;

// O finalization deste unit é dos últimos. Os formulários saem antes de todos, porque os
// componentes deles ainda usam o que outros units desfazem (a trava da libpq, por exemplo)
procedure FreeForms;
var
  I: Integer;
begin
  if Application = nil then
    Exit;
  for I := Application.ComponentCount - 1 downto 0 do
    if I < Application.ComponentCount then
      Application.Components[I].Free;
end;

initialization
  RegisterFindGlobalComponentProc(@FindRoot);
  // Os controles precisam estar registrados para o formulário (.lfm) os criar
  RegisterClasses([TLmxPanel, TLmxLabel, TLmxEdit, TLmxButton]);
  Application := TLmxApplication.Create(nil);
  AddExitProc(@FreeForms);

finalization
  UnregisterFindGlobalComponentProc(@FindRoot);
  FreeAndNil(Application);
end.
