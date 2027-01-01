unit LMX.Platform.Windows;

{$mode objfpc}{$H+}
// As mensagens do Windows trazem números que não cabem, de propósito
{$R-}{$Q-}

{ A janela do LMX no Windows }

interface

implementation

uses
  Windows, Messages, CommCtrl, Classes, SysUtils, Math, LMX.Graphics, LMX.Controls, LMX.Platform;

const
  WindowClass = 'LMXForm';
  CaretTimer = 1;
  WM_DPICHANGED = $02E0;
  WM_LMXTASK = WM_APP + $4C4;
  ButtonKeys = MK_LBUTTON or MK_RBUTTON or MK_MBUTTON or $20 or $40; // os dois últimos: XBUTTON1 e 2

type
  TGetDpiForWindow = function(AWindow: HWND): UINT; stdcall;

  { TWindowsWindow }

  TWindowsWindow = class(TLMXWindow)
  private
    FBitmap, FOldBitmap: HBITMAP;
    FMemory: HDC;
    FSkipChar: Boolean;  // o OnKeyDown ficou com a tecla: a letra dela não entra
    FSurrogate: WideChar;
    FTip: HWND;
    FTipText: String;
    procedure FreeBits;
    procedure Paint;
    procedure Mouse(AMessage: UINT; AKeys: WPARAM; AParam: LPARAM);
    function SetPointer: Boolean;
    procedure Limit(AInfo: PMinMaxInfo);
    function HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM; out AResult: LRESULT): Boolean;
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

  { TWindowsPlatform }

  TWindowsPlatform = class(TLMXPlatform)
  public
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

var
  Registered: Boolean = False;

function WindowProc(AWindow: HWND; AMessage: UINT; AWParam: WPARAM;
  ALParam: LPARAM): LRESULT; stdcall;
var
  Window: TWindowsWindow;
begin
  if AMessage = WM_NCCREATE then
  begin
    Window := TWindowsWindow(PCreateStruct(ALParam)^.lpCreateParams);
    Window.FHandle := AWindow;
    SetWindowLongPtr(AWindow, GWLP_USERDATA, LONG_PTR(Window));
  end;
  Window := TWindowsWindow(GetWindowLongPtr(AWindow, GWLP_USERDATA));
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
          PWideChar(UTF8Decode(LMXPlatform.Title)), MB_ICONERROR);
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
  Info.style := CS_DBLCLKS;
  Info.lpfnWndProc := @WindowProc;
  Info.hInstance := HInstance;
  Info.hCursor := LoadCursor(0, IDC_ARROW);
  Info.lpszClassName := WindowClass;
  if RegisterClassExW(Info) = 0 then
    RaiseLastOSError;
  Registered := True;
end;

{ Shift, Ctrl, Alt e os botões do mouse. AKeys: o que veio com a mensagem do mouse }
function ShiftState(AKeys: WPARAM): TShiftState;
begin
  Result := [];
  if GetKeyState(VK_SHIFT) < 0 then
    Include(Result, ssShift);
  if GetKeyState(VK_CONTROL) < 0 then
    Include(Result, ssCtrl);
  if GetKeyState(VK_MENU) < 0 then
    Include(Result, ssAlt);
  if AKeys and MK_LBUTTON <> 0 then
    Include(Result, ssLeft);
  if AKeys and MK_RBUTTON <> 0 then
    Include(Result, ssRight);
  if AKeys and MK_MBUTTON <> 0 then
    Include(Result, ssMiddle);
  if AKeys and $20 <> 0 then
    Include(Result, ssExtra1);
  if AKeys and $40 <> 0 then
    Include(Result, ssExtra2);
end;

{ TWindowsWindow }

destructor TWindowsWindow.Destroy;
begin
  Close;
  FreeBits;
  inherited Destroy;
end;

procedure TWindowsWindow.Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt);
var
  GetDpi: TGetDpiForWindow;
begin
  RegisterWindow;
  FHandle := CreateWindowExW(0, WindowClass, PWideChar(UTF8Decode(ATitle)),
    WS_OVERLAPPEDWINDOW, ALeft, ATop, 100, 100, ABehind, 0, HInstance, Self);
  if FHandle = 0 then
    RaiseLastOSError;
  // Só existe a partir do Windows 10
  Pointer(GetDpi) := GetProcAddress(GetModuleHandle('user32.dll'), 'GetDpiForWindow');
  if GetDpi <> nil then
    FScale := GetDpi(FHandle) / 96;
end;

procedure TWindowsWindow.Close;
begin
  if FHandle <> 0 then
    DestroyWindow(FHandle);
end;

procedure TWindowsWindow.SetTitle(const ATitle: String);
begin
  SetWindowTextW(FHandle, PWideChar(UTF8Decode(ATitle)));
end;

procedure TWindowsWindow.SetBehind(ABehind: PtrUInt);
begin
  SetWindowLongPtr(FHandle, GWLP_HWNDPARENT, LONG_PTR(ABehind));
end;

procedure TWindowsWindow.Show;
begin
  ShowWindow(FHandle, SW_SHOWNORMAL);
end;

procedure TWindowsWindow.Hide;
begin
  ShowWindow(FHandle, SW_HIDE);
end;

procedure TWindowsWindow.Minimize;
begin
  ShowWindow(FHandle, SW_MINIMIZE);
end;

function TWindowsWindow.Visible: Boolean;
begin
  Result := (FHandle <> 0) and IsWindowVisible(FHandle);
end;

function TWindowsWindow.Minimized: Boolean;
begin
  Result := IsIconic(FHandle);
end;

function TWindowsWindow.ClientSize: TSize;
var
  Client: TRect;
begin
  Client := Rect(0, 0, 0, 0);
  if FHandle <> 0 then
    GetClientRect(FHandle, Client);
  Result.cx := Client.Right;
  Result.cy := Client.Bottom;
end;

procedure TWindowsWindow.Resize(AWidth, AHeight: Integer);
var
  Client, Frame: TRect;
begin
  GetClientRect(FHandle, Client);
  GetWindowRect(FHandle, Frame);
  // A moldura é o que sobra entre a janela e a área cliente
  SetWindowPos(FHandle, 0, 0, 0, AWidth + Frame.Right - Frame.Left - Client.Right,
    AHeight + Frame.Bottom - Frame.Top - Client.Bottom, SWP_NOMOVE or SWP_NOZORDER or SWP_NOACTIVATE);
end;

procedure TWindowsWindow.Limit(AInfo: PMinMaxInfo);
var
  Client, Frame: TRect;
  Least, Most: TPoint;
begin
  if IsIconic(FHandle) then
    Exit;
  FOwner.WindowLimits(Least, Most);
  GetClientRect(FHandle, Client);
  GetWindowRect(FHandle, Frame);
  Dec(Frame.Right, Frame.Left + Client.Right);
  Dec(Frame.Bottom, Frame.Top + Client.Bottom);
  if Least.X > 0 then
    AInfo^.ptMinTrackSize.x := Least.X + Frame.Right;
  if Least.Y > 0 then
    AInfo^.ptMinTrackSize.y := Least.Y + Frame.Bottom;
  if Most.X > 0 then
    AInfo^.ptMaxTrackSize.x := Most.X + Frame.Right;
  if Most.Y > 0 then
    AInfo^.ptMaxTrackSize.y := Most.Y + Frame.Bottom;
end;

procedure TWindowsWindow.FreeBits;
begin
  if FMemory = 0 then
    Exit;
  SelectObject(FMemory, FOldBitmap);
  DeleteObject(FBitmap);
  DeleteDC(FMemory);
  FMemory := 0;
  FBits := nil;
end;

function TWindowsWindow.NeedBits: Boolean;
var
  Info: Windows.TBitmapInfo;
  Size: TSize;
begin
  Size := ClientSize;
  Size.cx := Max(Size.cx, 1);
  Size.cy := Max(Size.cy, 1);
  Result := (FBits = nil) or (Size.cx <> FPixelWidth) or (Size.cy <> FPixelHeight);
  if not Result then
    Exit;
  FreeBits;
  FPixelWidth := Size.cx;
  FPixelHeight := Size.cy;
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
end;

procedure TWindowsWindow.Redraw(const AArea: TRect);
begin
  if FHandle <> 0 then
    InvalidateRect(FHandle, @AArea, False);
end;

procedure TWindowsWindow.Paint;
var
  Info: TPaintStruct;
  DC: HDC;
begin
  DC := BeginPaint(FHandle, Info);
  try
    FOwner.WindowPaint(Info.rcPaint);
    with Info.rcPaint do
      BitBlt(DC, Left, Top, Right - Left, Bottom - Top, FMemory, Left, Top, SRCCOPY);
    GdiFlush;
  finally
    EndPaint(FHandle, Info);
  end;
end;

procedure TWindowsWindow.StartBlink;
begin
  SetTimer(FHandle, CaretTimer, 530, nil);
end;

procedure TWindowsWindow.Capture(AOn: Boolean);
begin
  if AOn then
    SetCapture(FHandle)
  else
    ReleaseCapture;
end;

procedure TWindowsWindow.Post(ATask: TLMXTask);
begin
  PostMessageW(FHandle, WM_LMXTASK, Ord(ATask), 0);
end;

procedure TWindowsWindow.PostClose;
begin
  PostMessageW(FHandle, WM_CLOSE, 0, 0);
end;

procedure TWindowsWindow.Send(ATask: TLMXTask);
begin
  SendMessageW(FHandle, WM_LMXTASK, Ord(ATask), 0);
end;

procedure TWindowsWindow.Mouse(AMessage: UINT; AKeys: WPARAM; AParam: LPARAM);
var
  Track: TTrackMouseEvent;
  Button: TMouseButton;
  Action: TLMXMouseAction;
  Double: Boolean;
begin
  Button := mbLeft;
  case AMessage of
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK: Button := mbRight;
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MBUTTONDBLCLK: Button := mbMiddle;
    WM_XBUTTONDOWN, WM_XBUTTONUP, WM_XBUTTONDBLCLK:
      if HiWord(DWORD(AKeys)) = 1 then
        Button := mbExtra1
      else
        Button := mbExtra2;
  end;
  Double := False;
  Action := maDown;
  case AMessage of
    WM_LBUTTONDBLCLK, WM_RBUTTONDBLCLK, WM_MBUTTONDBLCLK, WM_XBUTTONDBLCLK: Double := True;
    WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP, WM_XBUTTONUP: Action := maUp;
    WM_MOUSEMOVE:
    begin
      Action := maMove;
      Track := Default(TTrackMouseEvent);
      Track.cbSize := SizeOf(Track);
      Track.dwFlags := TME_LEAVE;
      Track.hwndTrack := FHandle;
      Windows.TrackMouseEvent(@Track);
    end;
  end;
  FOwner.WindowMouse(Action, Button, ShiftState(AKeys), Double, AKeys and ButtonKeys <> 0,
    SmallInt(LoWord(DWORD(AParam))), SmallInt(HiWord(DWORD(AParam))));
end;

function TWindowsWindow.SetPointer: Boolean;
var
  P: TPoint;
  Arrow: PChar;
begin
  Result := True;
  GetCursorPos(P);
  ScreenToClient(FHandle, P);
  Arrow := IDC_ARROW;
  case FOwner.WindowCursor(P.X, P.Y) of
    crDefault: Exit(False);
    crNone:
    begin
      SetCursor(0);
      Exit;
    end;
    crCross: Arrow := IDC_CROSS;
    crIBeam: Arrow := IDC_IBEAM;
    crSizeNESW, crSizeNE, crSizeSW: Arrow := IDC_SIZENESW;
    crSizeNWSE, crSizeNW, crSizeSE: Arrow := IDC_SIZENWSE;
    crSizeNS, crSizeN, crSizeS, crVSplit: Arrow := IDC_SIZENS;
    crSizeWE, crSizeW, crSizeE, crHSplit: Arrow := IDC_SIZEWE;
    crSizeAll: Arrow := IDC_SIZEALL;
    crUpArrow: Arrow := IDC_UPARROW;
    crHourGlass, crSQLWait: Arrow := IDC_WAIT;
    crAppStart: Arrow := IDC_APPSTARTING;
    crNo, crNoDrop: Arrow := IDC_NO;
    crHelp: Arrow := IDC_HELP;
    crHandPoint: Arrow := IDC_HAND;
  end;
  SetCursor(LoadCursor(0, Arrow));
end;

type
  // Sem o lpReserved, que só a comctl32 6 conhece: o programa pode não ter o manifesto dela
  TTipInfo = record
    Size, Flags: UINT;
    Window: HWND;
    Id: PtrUInt;
    Area: TRect;
    Instance: HINST;
    Text: PWideChar;
    Param: LPARAM;
  end;

{ A dica é a janelinha do Windows, que cuida do tempo e do lugar. Vazio: nenhuma }
procedure TWindowsWindow.Tip(const AText: String);
var
  Info: TTipInfo;
  Wide: UnicodeString;
begin
  if (AText = FTipText) or (FHandle = 0) then
    Exit;
  FTipText := AText;
  Wide := UTF8Decode(AText);
  Info := Default(TTipInfo);
  Info.Size := SizeOf(Info);
  Info.Flags := TTF_IDISHWND or TTF_SUBCLASS;
  Info.Window := FHandle;
  Info.Id := FHandle;
  Info.Text := PWideChar(Wide);
  if FTip = 0 then
  begin
    InitCommonControls;
    FTip := CreateWindowExW(WS_EX_TOPMOST, 'tooltips_class32', nil,
      WS_POPUP or TTS_ALWAYSTIP or TTS_NOPREFIX, 0, 0, 0, 0, FHandle, 0, HInstance, nil);
    SendMessageW(FTip, TTM_ADDTOOLW, 0, LPARAM(@Info));
    // Com uma largura, a dica aceita mais de uma linha
    SendMessageW(FTip, TTM_SETMAXTIPWIDTH, 0, Round(400 * FScale));
  end
  else
  begin
    // A anterior some, e o tempo de espera recomeça
    SendMessageW(FTip, TTM_POP, 0, 0);
    SendMessageW(FTip, TTM_UPDATETIPTEXTW, 0, LPARAM(@Info));
  end;
end;

function TWindowsWindow.HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM;
  out AResult: LRESULT): Boolean;
var
  Text: UnicodeString;
  Code: Word;
  P: TPoint;
  Place: TRect;
begin
  Result := True;
  AResult := 0;
  case AMessage of
    WM_PAINT: Paint;
    WM_ERASEBKGND: AResult := 1;
    WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONDBLCLK,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MBUTTONDBLCLK: Mouse(AMessage, AWParam, ALParam);
    WM_RBUTTONUP:
    begin
      Mouse(AMessage, AWParam, ALParam);
      // O Windows ainda a troca pelo pedido do menu
      Result := False;
    end;
    WM_XBUTTONDOWN, WM_XBUTTONUP, WM_XBUTTONDBLCLK:
    begin
      Mouse(AMessage, AWParam, ALParam);
      AResult := 1;
    end;
    WM_CAPTURECHANGED:
      if HWND(ALParam) <> FHandle then
        FOwner.WindowCancel;
    WM_MOUSELEAVE:
    begin
      Tip('');
      FOwner.WindowLeave;
    end;
    WM_MOUSEWHEEL:
    begin
      P.X := SmallInt(LoWord(DWORD(ALParam)));
      P.Y := SmallInt(HiWord(DWORD(ALParam)));
      ScreenToClient(FHandle, P);
      FOwner.WindowWheel(SmallInt(HiWord(DWORD(AWParam))), ShiftState(LoWord(DWORD(AWParam))), P.X, P.Y);
    end;
    WM_SETCURSOR:
      if (LoWord(DWORD(ALParam)) = HTCLIENT) and SetPointer then
        AResult := 1
      else
        Result := False;
    WM_KEYDOWN, WM_SYSKEYDOWN:
    begin
      FSkipChar := False;
      Code := AWParam;
      if not FOwner.WindowKeyDown(Code, ShiftState(0), AMessage = WM_SYSKEYDOWN,
        ALParam and $40000000 <> 0) then
      begin
        FSkipChar := True;
        Exit;
      end;
      // Com outra tecla no lugar, a letra desta não vale mais
      FSkipChar := Code <> AWParam;
      // Alt+F4 e os outros do Windows
      if AMessage = WM_SYSKEYDOWN then
        Result := FSkipChar;
    end;
    WM_KEYUP, WM_SYSKEYUP:
    begin
      Code := AWParam;
      if FOwner.WindowKeyUp(Code, ShiftState(0)) then
        Result := AMessage = WM_KEYUP;
    end;
    WM_CHAR:
    begin
      // O Tab já levou o foco
      if FSkipChar or (AWParam = VK_TAB) then
        Exit;
      if (AWParam >= $D800) and (AWParam <= $DBFF) then
      begin
        FSurrogate := WideChar(AWParam);
        Exit;
      end;
      Text := WideChar(AWParam);
      if (AWParam >= $DC00) and (AWParam <= $DFFF) then
        Text := FSurrogate + Text;
      FOwner.WindowText(Text);
    end;
    WM_ACTIVATE:
    begin
      FOwner.WindowActive(LoWord(DWORD(AWParam)) <> WA_INACTIVE);
      // O Windows dá o teclado à janela
      Result := False;
    end;
    WM_TIMER: FOwner.WindowBlink;
    WM_SIZE:
    begin
      FOwner.WindowResized;
      InvalidateRect(FHandle, nil, False);
    end;
    WM_GETMINMAXINFO: Limit(PMinMaxInfo(ALParam));
    WM_DPICHANGED:
    begin
      FScale := LoWord(DWORD(AWParam)) / 96;
      // O lugar que o Windows sugere. O tamanho é o do formulário
      Place := PRect(ALParam)^;
      SetWindowPos(FHandle, 0, Place.Left, Place.Top, 0, 0, SWP_NOSIZE or SWP_NOZORDER or SWP_NOACTIVATE);
      FOwner.WindowScaled;
    end;
    WM_CLOSE: FOwner.WindowClose;
    WM_LMXTASK: FOwner.WindowTask(TLMXTask(AWParam));
    WM_DESTROY:
    begin
      KillTimer(FHandle, CaretTimer);
      FHandle := 0;
      // O Windows a destrói junto com a dona
      FTip := 0;
      FTipText := '';
      FOwner.WindowGone;
    end;
  else
    Result := False;
  end;
end;

{ TWindowsPlatform }

function TWindowsPlatform.NewWindow(AOwner: ILMXWindowOwner): TLMXWindow;
begin
  Result := TWindowsWindow.Create(AOwner);
end;

function TWindowsPlatform.NextEvent: Boolean;
var
  Message: TMsg;
begin
  Result := Integer(GetMessageW(@Message, 0, 0, 0)) > 0;
  if not Result then
    Exit;
  TranslateMessage(Message);
  DispatchMessageW(Message);
end;

procedure TWindowsPlatform.Quit;
begin
  PostQuitMessage(0);
end;

function TWindowsPlatform.ActiveWindow: PtrUInt;
begin
  Result := GetActiveWindow;
end;

procedure TWindowsPlatform.Activate(AWindow: PtrUInt);
begin
  SetActiveWindow(AWindow);
end;

type
  TWindowList = class
    Items: array of HWND;
  end;

function StopWindow(AWindow: HWND; AList: LPARAM): WINBOOL; stdcall;
begin
  Result := True;
  if not IsWindowVisible(AWindow) or not IsWindowEnabled(AWindow) then
    Exit;
  with TWindowList(AList) do
  begin
    SetLength(Items, Length(Items) + 1);
    Items[High(Items)] := AWindow;
  end;
end;

function TWindowsPlatform.StopWindows: TObject;
var
  Window: HWND;
begin
  Result := TWindowList.Create;
  EnumThreadWindows(GetCurrentThreadId, @StopWindow, LPARAM(Result));
  for Window in TWindowList(Result).Items do
    EnableWindow(Window, False);
end;

procedure TWindowsPlatform.ResumeWindows(AStopped: TObject);
var
  Window: HWND;
begin
  for Window in TWindowList(AStopped).Items do
    EnableWindow(Window, True);
  AStopped.Free;
end;

procedure TWindowsPlatform.CopyText(AWindow: PtrUInt; const AText: UnicodeString);
var
  Memory: HGLOBAL;
  Size: SizeUInt;
begin
  if not OpenClipboard(AWindow) then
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

function TWindowsPlatform.PasteText: UnicodeString;
var
  Memory: HGLOBAL;
begin
  Result := '';
  if not OpenClipboard(0) then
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

procedure TWindowsPlatform.ShowMessage(const AText: String);
begin
  MessageBoxW(GetActiveWindow, PWideChar(UTF8Decode(AText)), PWideChar(UTF8Decode(Title)), MB_OK);
end;

function TWindowsPlatform.Confirm(AWindow: PtrUInt; const AText: String): Boolean;
begin
  Result := MessageBoxW(AWindow, PWideChar(UTF8Decode(AText)), PWideChar(UTF8Decode(Title)),
    MB_YESNO or MB_ICONQUESTION) = IDYES;
end;

{ O ParamStr(0) vem na página de código do Windows, e o LMX conta com UTF-8 }
function TWindowsPlatform.ProgramFile: String;
var
  Path: array[0..32767] of WideChar;
  Wide: UnicodeString;
begin
  SetString(Wide, PWideChar(@Path[0]), GetModuleFileNameW(0, @Path[0], Length(Path)));
  Result := UTF8Encode(Wide);
end;

function TWindowsPlatform.Milliseconds: Double;
var
  Frequency, Count: Int64;
begin
  QueryPerformanceFrequency(Frequency);
  QueryPerformanceCounter(Count);
  Result := Count * 1000 / Frequency;
end;

initialization
  LMXPlatform := TWindowsPlatform.Create;
end.
