unit LMX.Forms;

{$mode objfpc}{$H+}
// As mensagens do Windows trazem números que não cabem, de propósito
{$R-}{$Q-}

{
  A janela e o programa do LMX, sem LCL. TLMXForm é uma janela do Windows que desenha a árvore
  de controles; Application a cria, mostra a primeira e atende as mensagens.
}

interface

uses
  Windows, Messages, Classes, SysUtils, Math, LMX.Canvas, LMX.Skia.Canvas, LMX.Graphics,
  LMX.Controls;

type
  TCloseAction = (caNone, caHide, caFree, caMinimize);
  TCloseEvent = procedure(Sender: TObject; var CloseAction: TCloseAction) of object;
  TCloseQueryEvent = procedure(Sender: TObject; var CanClose: Boolean) of object;

  { TLMXForm }

  TLMXForm = class(TLMXControl, ILMXHost)
  private
    FHandle: HWND;
    FScale: Single;
    FBits: Pointer;
    FBitmap, FOldBitmap: HBITMAP;
    FMemory: HDC;
    FPixelWidth, FPixelHeight: Integer;
    FSurface: ILMXCanvas;
    FFocused, FHover, FCaptured: TLMXControl;
    FEntered: TLMXControl;  // o último que recebeu o OnEnter. O formulário: nenhum
    FHeld: TLMXControl;     // o de antes, enquanto o foco anda
    FClicked: TLMXControl;  // onde o botão esquerdo desceu
    FTarget: TLMXControl;   // quem está recebendo um evento: fica nil se ele for liberado
    FMoving: Boolean;       // os eventos do foco estão sendo chamados
    FSilent: Boolean;       // o mouse está sobre um desabilitado
    FSkipChar: Boolean;     // o OnKeyDown ficou com a tecla: a letra dela não entra
    FKeyPreview: Boolean;
    FModal, FEnded: Boolean;  // dentro do ShowModal, e ele já pode terminar
    FModalResult: TModalResult;
    FOwnerWindow: HWND;       // a janela que fica atrás desta no ShowModal
    FCaretShown: Boolean;
    FSurrogate: WideChar;
    FWheel: Integer;
    FFrameMs: Double;
    FReady: Boolean; // a janela já tem o tamanho do formulário, e passa a mandar nele
    FSizing: Boolean;
    FTip: HWND;
    FTipText: String;
    FOnCreate, FOnShow, FOnDestroy, FOnHide, FOnActivate, FOnDeactivate: TNotifyEvent;
    FOnClose: TCloseEvent;
    FOnCloseQuery: TCloseQueryEvent;
    function GetClientWidth: Integer;
    function GetClientHeight: Integer;
    procedure SetClientWidth(AValue: Integer);
    procedure SetClientHeight(AValue: Integer);
    procedure FreeSurface;
    procedure NeedSurface;
    procedure PaintWindow;
    procedure ResizeWindow(AFrame: PRect);
    procedure WindowResized;
    procedure LimitWindow(AInfo: PMinMaxInfo);
    procedure Mouse(AMessage: UINT; AKeys: WPARAM; AParam: LPARAM);
    procedure SetHover(AControl: TLMXControl);
    procedure Wheel(ADelta: Integer; AKeys: WPARAM; AParam: LPARAM);
    function Target(AControl: TLMXControl): TLMXControl;
    procedure MoveFocus;
    function KeyEvent(var AKey: Word; AUp: Boolean): Boolean;
    procedure Typed(AText: UnicodeString);
    procedure CloseWindow;
    procedure EndModal;
    function ClickAnswer(AParent: TLMXControl; AKey: TLMXKey): Boolean;
    procedure SetModalResult(AValue: TModalResult);
    function SetPointer: Boolean;
    procedure Key(ACode: WPARAM);
    procedure FocusNext(AStep: Integer);
    procedure ShowTip(const AText: String);
    procedure CollectFocusable(AParent: TLMXControl; AList: TFPList);
    function HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM; out AResult: LRESULT): Boolean;
    // ILMXHost
    procedure Redraw;
    procedure Focus(AControl: TLMXControl);
    function GetFocused: TLMXControl;
    function ILMXHost.Focused = GetFocused;
    function CaretShown: Boolean;
    procedure CopyText(const AText: UnicodeString);
    function PasteText: UnicodeString;
    function Confirm(const AText: String): Boolean;
    procedure Leaving(AControl: TLMXControl);
    function Measure: ILMXCanvas;
  protected
    procedure Notification(AComponent: TComponent; AOperation: TOperation); override;
    procedure SetCaption(const AValue: String); override;
    function Host: ILMXHost; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    // Lê o formulário (.lfm) com o nome da classe, se o programa tiver um
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure SetBounds(ALeft, ATop, AWidth, AHeight: Integer); override;
    procedure Show;
    procedure Hide;
    /// <summary>Mostra o formulário e espera ele fechar, com os outros parados. Devolve o
    /// ModalResult, que é mrCancel se a pessoa fechar a janela.</summary>
    function ShowModal: Integer;
    // Diferente de mrNone, termina o ShowModal
    property ModalResult: TModalResult read FModalResult write FModalResult;
    // Fecha, se o OnCloseQuery deixar: a principal encerra o programa, as outras só se escondem
    procedure Close;
    // Libera o formulário depois que o evento em andamento terminar
    procedure Release;
    procedure FocusControl(AControl: TLMXControl);
    // O controle com o teclado, ou nil
    property ActiveControl: TLMXControl read FFocused write FocusControl;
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
    /// <summary>O menor e o maior tamanho por dentro da janela.</summary>
    property Constraints;
    /// <summary>A cor do fundo da janela.</summary>
    property Color;
    /// <summary>A fonte dos controles que não escolherem outra.</summary>
    property Font;
    /// <summary>O ponteiro do mouse na janela, e nos controles com crDefault.</summary>
    property Cursor;
    property Hint;
    /// <summary>Mostra as dicas da janela e dos controles que usam o ParentShowHint.</summary>
    property ShowHint;
    /// <summary>Os eventos das teclas vêm primeiro para o formulário, e depois para o controle.</summary>
    property KeyPreview: Boolean read FKeyPreview write FKeyPreview default False;
    property OnCreate: TNotifyEvent read FOnCreate write FOnCreate;
    property OnShow: TNotifyEvent read FOnShow write FOnShow;
    property OnDestroy: TNotifyEvent read FOnDestroy write FOnDestroy;
    property OnHide: TNotifyEvent read FOnHide write FOnHide;
    property OnActivate: TNotifyEvent read FOnActivate write FOnActivate;
    property OnDeactivate: TNotifyEvent read FOnDeactivate write FOnDeactivate;
    /// <summary>CanClose := False não deixa o formulário fechar.</summary>
    property OnCloseQuery: TCloseQueryEvent read FOnCloseQuery write FOnCloseQuery;
    /// <summary>O formulário vai fechar. CloseAction diz como: caNone desiste, e caFree o libera.</summary>
    property OnClose: TCloseEvent read FOnClose write FOnClose;
    property OnResize;
    property OnClick;
    property OnDblClick;
    property OnMouseDown;
    property OnMouseMove;
    property OnMouseUp;
    property OnMouseEnter;
    property OnMouseLeave;
    property OnMouseWheel;
    property OnKeyDown;
    property OnKeyPress;
    property OnUTF8KeyPress;
    property OnKeyUp;
  end;

  TLMXFormClass = class of TLMXForm;

  { TLMXApplication }

  TLMXApplication = class(TComponent)
  private
    FMainForm: TLMXForm;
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
    property MainForm: TLMXForm read FMainForm;
    property Title: String read FTitle write FTitle;
  end;

var
  Application: TLMXApplication;

procedure ShowMessage(const AText: String);

implementation

uses
  CommCtrl;

{ O ParamStr(0) vem na página de código do Windows, e o LMX conta com UTF-8 }
function ProgramFile: UnicodeString;
var
  Path: array[0..32767] of WideChar;
begin
  SetString(Result, PWideChar(@Path[0]), GetModuleFileNameW(0, @Path[0], Length(Path)));
end;

const
  WindowClass = 'LMXForm';
  CaretTimer = 1;
  FormColor = $FFF3F3F3;
  WM_DPICHANGED = $02E0;
  WM_LMXRELEASE = WM_APP + $4C4;
  WM_LMXENDMODAL = WM_LMXRELEASE + 1;
  ButtonKeys = MK_LBUTTON or MK_RBUTTON or MK_MBUTTON or $20 or $40; // os dois últimos: XBUTTON1 e 2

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
  // E o que só existe na fonte da LCL, como CharSet
  if (AInstance is TLMXForm) or (AInstance is TLMXFont) then
  begin
    AHandled := True;
    ASkip := True;
  end;
end;

function WindowProc(AWindow: HWND; AMessage: UINT; AWParam: WPARAM;
  ALParam: LPARAM): LRESULT; stdcall;
var
  Window: TLMXForm;
begin
  if AMessage = WM_NCCREATE then
    SetWindowLongPtr(AWindow, GWLP_USERDATA,
      LONG_PTR(PCreateStruct(ALParam)^.lpCreateParams));
  Window := TLMXForm(GetWindowLongPtr(AWindow, GWLP_USERDATA));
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
  Info.style := CS_DBLCLKS;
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

{ TLMXApplication }

procedure TLMXApplication.Initialize;
begin
  if FTitle = '' then
    FTitle := ChangeFileExt(ExtractFileName(String(ProgramFile)), '');
end;

procedure TLMXApplication.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if (AOperation = opRemove) and (AComponent = FMainForm) then
    FMainForm := nil;
end;

procedure TLMXApplication.CreateForm(AClass: TComponentClass; out AForm);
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
  if (FMainForm = nil) and (Form is TLMXForm) then
    FMainForm := TLMXForm(Form);
end;

procedure TLMXApplication.Run;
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

procedure TLMXApplication.Terminate;
begin
  PostQuitMessage(0);
end;

{ TLMXForm }

constructor TLMXForm.Create(AOwner: TComponent);
var
  Stream: TResourceStream;
  Reader: TReader;
  Skipper: TSkipper;
begin
  FEntered := Self;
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

destructor TLMXForm.Destroy;
begin
  if Assigned(FOnDestroy) then
    FOnDestroy(Self);
  // Daqui em diante, fechar a janela não chama mais os eventos
  Destroying;
  if FHandle <> 0 then
    DestroyWindow(FHandle);
  FreeSurface;
  inherited Destroy;
end;

procedure TLMXForm.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if AOperation <> opRemove then
    Exit;
  if AComponent = FFocused then
    FFocused := nil;
  if AComponent = FEntered then
    FEntered := Self;
  if AComponent = FHeld then
    FHeld := nil;
  if AComponent = FClicked then
    FClicked := nil;
  if AComponent = FTarget then
    FTarget := nil;
  if AComponent = FHover then
    FHover := nil;
  if AComponent = FCaptured then
    FCaptured := nil;
end;

function TLMXForm.GetClientWidth: Integer;
begin
  Result := Width;
end;

function TLMXForm.GetClientHeight: Integer;
begin
  Result := Height;
end;

procedure TLMXForm.SetClientWidth(AValue: Integer);
begin
  Width := AValue;
end;

procedure TLMXForm.SetClientHeight(AValue: Integer);
begin
  Height := AValue;
end;

procedure TLMXForm.SetCaption(const AValue: String);
begin
  inherited SetCaption(AValue);
  if FHandle <> 0 then
    SetWindowTextW(FHandle, PWideChar(UTF8Decode(AValue)));
end;

function TLMXForm.Host: ILMXHost;
begin
  Result := Self;
end;

procedure TLMXForm.Paint(const ACanvas: ILMXCanvas);
begin
  if Color = clNone then
    ACanvas.Clear(FormColor)
  else
    ACanvas.Clear(LMXColor(Color, FormColor));
end;

procedure TLMXForm.Show;
var
  GetDpi: TGetDpiForWindow;
begin
  if FHandle = 0 then
  begin
    RegisterWindow;
    FHandle := CreateWindowExW(0, WindowClass, PWideChar(UTF8Decode(Caption)),
      WS_OVERLAPPEDWINDOW, Left, Top, 100, 100, FOwnerWindow, 0,
      HInstance, Self);
    if FHandle = 0 then
      RaiseLastOSError;
    // Só existe a partir do Windows 10
    Pointer(GetDpi) := GetProcAddress(GetModuleHandle('user32.dll'), 'GetDpiForWindow');
    if GetDpi <> nil then
      FScale := GetDpi(FHandle) / 96;
    ResizeWindow(nil);
    FReady := True;
    ResizeTree;
  end;
  if Assigned(FOnShow) then
    FOnShow(Self);
  // O OnCreate ou o OnShow podem ter escolhido outro
  if FFocused = nil then
    FocusNext(1);
  ShowWindow(FHandle, SW_SHOWNORMAL);
end;

procedure TLMXForm.Hide;
begin
  if (FHandle = 0) or not IsWindowVisible(FHandle) then
    Exit;
  ShowWindow(FHandle, SW_HIDE);
  if Assigned(FOnHide) then
    FOnHide(Self);
end;

procedure TLMXForm.Close;
begin
  if FHandle <> 0 then
    PostMessageW(FHandle, WM_CLOSE, 0, 0);
end;

procedure TLMXForm.Release;
begin
  if FHandle <> 0 then
    PostMessageW(FHandle, WM_LMXRELEASE, 0, 0)
  else
    Free;
end;

procedure TLMXForm.CloseWindow;
var
  Can: Boolean;
  Action: TCloseAction;
begin
  if FModal then
  begin
    // Quem fecha é o ShowModal
    if FModalResult = mrNone then
      FModalResult := mrCancel;
    Exit;
  end;
  Can := True;
  if Assigned(FOnCloseQuery) then
    FOnCloseQuery(Self, Can);
  if not Can then
    Exit;
  Action := caHide;
  if Assigned(FOnClose) then
    FOnClose(Self, Action);
  case Action of
    caNone: ;
    caMinimize: ShowWindow(FHandle, SW_MINIMIZE);
  else
    if Self = Application.MainForm then
      // O WM_DESTROY encerra o programa
      DestroyWindow(FHandle)
    else
    begin
      Hide;
      if Action = caFree then
        Release;
    end;
  end;
end;

procedure TLMXForm.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
var
  W, H: Integer;
begin
  W := Width;
  H := Height;
  inherited SetBounds(ALeft, ATop, AWidth, AHeight);
  if FReady and not FSizing and ((W <> Width) or (H <> Height)) then
    ResizeWindow(nil);
end;

{ A pessoa mudou o tamanho da janela: os controles acompanham }
procedure TLMXForm.WindowResized;
var
  Client: TRect;
begin
  if not FReady or FSizing or IsIconic(FHandle) then
    Exit;
  GetClientRect(FHandle, Client);
  FSizing := True;
  try
    SetBounds(Left, Top, Max(Round(Client.Right / FScale), 1), Max(Round(Client.Bottom / FScale), 1));
  finally
    FSizing := False;
  end;
end;

procedure TLMXForm.LimitWindow(AInfo: PMinMaxInfo);
var
  Client, Frame: TRect;

  function Whole(ASize, AFrame: Integer): Integer;
  begin
    Result := Round(ASize * FScale) + AFrame;
  end;

begin
  if not FReady or IsIconic(FHandle) then
    Exit;
  GetClientRect(FHandle, Client);
  GetWindowRect(FHandle, Frame);
  Dec(Frame.Right, Frame.Left + Client.Right);
  Dec(Frame.Bottom, Frame.Top + Client.Bottom);
  with Constraints do
  begin
    if MinWidth > 0 then
      AInfo^.ptMinTrackSize.x := Whole(MinWidth, Frame.Right);
    if MinHeight > 0 then
      AInfo^.ptMinTrackSize.y := Whole(MinHeight, Frame.Bottom);
    if MaxWidth > 0 then
      AInfo^.ptMaxTrackSize.x := Whole(MaxWidth, Frame.Right);
    if MaxHeight > 0 then
      AInfo^.ptMaxTrackSize.y := Whole(MaxHeight, Frame.Bottom);
  end;
end;

{ AFrame: o lugar que o Windows sugeriu ao mudar de tela, ou nil }
procedure TLMXForm.ResizeWindow(AFrame: PRect);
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

procedure TLMXForm.FreeSurface;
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

procedure TLMXForm.NeedSurface;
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
  FSurface := LMXCreateSurface(FBits, FPixelWidth, FPixelHeight, FPixelWidth * 4, FScale);
end;

procedure TLMXForm.PaintWindow;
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

procedure TLMXForm.SetModalResult(AValue: TModalResult);
begin
  FModalResult := AValue;
end;

{ O OnCloseQuery e o OnClose no fim do ShowModal. Cada um pode desistir }
procedure TLMXForm.EndModal;
var
  Can: Boolean;
  Action: TCloseAction;
begin
  Can := True;
  if Assigned(FOnCloseQuery) then
    FOnCloseQuery(Self, Can);
  if not Can then
    Exit;
  Action := caHide;
  if Assigned(FOnClose) then
    FOnClose(Self, Action);
  if Action in [caNone, caMinimize] then
    Exit;
  FEnded := True;
  if Action = caFree then
    Release;
end;

type
  TWindowList = class
    Items: array of HWND;
  end;

{ As janelas do programa que o ShowModal tem que parar }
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

function TLMXForm.ShowModal: Integer;
var
  Message: TMsg;
  Stopped: TWindowList;
  Window, Behind: HWND;
begin
  if FModal or (FHandle <> 0) and IsWindowVisible(FHandle) then
    raise EInvalidOperation.CreateFmt('%s já está aberto.', [Name]);
  Behind := GetActiveWindow;
  if (Behind = 0) and (Application.MainForm <> nil) and (Application.MainForm <> Self) then
    Behind := Application.MainForm.Handle;
  Stopped := TWindowList.Create;
  FModal := True;
  FEnded := False;
  FModalResult := mrNone;
  try
    EnumThreadWindows(GetCurrentThreadId, @StopWindow, LPARAM(Stopped));
    for Window in Stopped.Items do
      EnableWindow(Window, False);
    FOwnerWindow := Behind;
    if FHandle <> 0 then
      SetWindowLongPtr(FHandle, GWLP_HWNDPARENT, LONG_PTR(Behind));
    Show;
    while FHandle <> 0 do
    begin
      if FModalResult <> mrNone then
      begin
        // Por uma mensagem, um erro no OnClose aparece como os outros
        SendMessageW(FHandle, WM_LMXENDMODAL, 0, 0);
        if FEnded then
          Break;
        FModalResult := mrNone;
      end;
      if Integer(GetMessageW(@Message, 0, 0, 0)) <= 0 then
      begin
        // O programa está terminando: o Run também precisa saber
        PostQuitMessage(Message.wParam);
        Break;
      end;
      TranslateMessage(Message);
      DispatchMessageW(Message);
    end;
    if FModalResult = mrNone then
      FModalResult := mrCancel;
    Result := FModalResult;
  finally
    // Antes de esconder: senão o Windows ativaria a janela de outro programa
    for Window in Stopped.Items do
      EnableWindow(Window, True);
    Stopped.Free;
    FModal := False;
    FOwnerWindow := 0;
    Hide;
    if FHandle <> 0 then
      SetWindowLongPtr(FHandle, GWLP_HWNDPARENT, 0);
    if Behind <> 0 then
      SetActiveWindow(Behind);
  end;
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

{ Guarda quem vai receber um evento. Se ele for liberado no evento, FTarget fica nil }
function TLMXForm.Target(AControl: TLMXControl): TLMXControl;
begin
  FTarget := AControl;
  if AControl <> Self then
    AControl.FreeNotification(Self);
  Result := AControl;
end;

procedure TLMXForm.SetHover(AControl: TLMXControl);
var
  Old: TLMXControl;
begin
  if AControl = FHover then
    Exit;
  Old := FHover;
  FHover := AControl;
  if (AControl <> nil) and (AControl <> Self) then
    AControl.FreeNotification(Self);
  if Old <> nil then
  begin
    Old.MouseLeave;
    Old.DoMouseLeave;
  end;
  // O evento pode ter escondido ou liberado o novo
  if (AControl <> nil) and (FHover = AControl) then
    AControl.DoMouseEnter;
end;

procedure TLMXForm.Mouse(AMessage: UINT; AKeys: WPARAM; AParam: LPARAM);
var
  X, Y: Single;
  Hit, Up: TLMXControl;
  Track: TTrackMouseEvent;
  Button: TMouseButton;
  Shift: TShiftState;
  Double: Boolean;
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
  begin
    Hit := ControlAt(X, Y);
    ShowTip(Hit.ShownHint);
    // Um desabilitado segura o mouse, e não faz nada com ele
    FSilent := not Hit.IsEnabled;
    if FSilent then
      Hit := Self;
  end;
  SetHover(Hit);
  if FHover <> Hit then
    Exit;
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
  Shift := ShiftState(AKeys);
  Double := False;
  case AMessage of
    WM_LBUTTONDBLCLK, WM_RBUTTONDBLCLK, WM_MBUTTONDBLCLK, WM_XBUTTONDBLCLK:
    begin
      Double := Hit.TakesDblClick;
      if Double then
        Include(Shift, ssDouble);
    end;
  end;
  case AMessage of
    WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN, WM_XBUTTONDOWN,
    WM_LBUTTONDBLCLK, WM_RBUTTONDBLCLK, WM_MBUTTONDBLCLK, WM_XBUTTONDBLCLK:
    begin
      Target(Hit);
      if Button = mbLeft then
      begin
        FClicked := nil;
        if Hit.CanFocus then
        begin
          Focus(Hit);
          // O OnExit do outro pode ter ficado com o foco, ou mudado este
          if (FTarget <> Hit) or (FFocused <> Hit) then
            Exit;
        end;
      end;
      FCaptured := Hit;
      SetCapture(FHandle);
      if FSilent then
        Exit;
      if Button = mbLeft then
      begin
        Hit.MouseDown(X, Y, ssShift in Shift);
        if FTarget <> Hit then
          Exit;
        if not Double and Hit.Clickable and (FCaptured = Hit) then
          FClicked := Hit;
      end;
      Hit.DoMouseDown(Button, Shift, X, Y);
      if Double and (Button = mbLeft) and (FTarget = Hit) and Hit.Clickable then
        Hit.DblClick;
    end;
    WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP, WM_XBUTTONUP:
    begin
      Target(Hit);
      // Antes de soltar: o clique pode fechar a janela
      if AKeys and ButtonKeys = 0 then
      begin
        FCaptured := nil;
        ReleaseCapture;
      end;
      if FSilent then
        Exit;
      if Button = mbLeft then
      begin
        Up := FClicked;
        FClicked := nil;
        Hit.MouseUp(X, Y);
        if (Up = Hit) and (X >= 0) and (Y >= 0) and (X < Hit.Width) and (Y < Hit.Height) then
          Hit.Click;
      end;
      if FTarget = Hit then
        Hit.DoMouseUp(Button, Shift, X, Y);
    end;
  else
    Track := Default(TTrackMouseEvent);
    Track.cbSize := SizeOf(Track);
    Track.dwFlags := TME_LEAVE;
    Track.hwndTrack := FHandle;
    Windows.TrackMouseEvent(@Track);
    if FSilent then
      Exit;
    Target(Hit);
    Hit.MouseMove(X, Y);
    if FTarget = Hit then
      Hit.DoMouseMove(Shift, X, Y);
  end;
end;

{ A roda vai para quem está debaixo do mouse, e não para quem tem o foco }
procedure TLMXForm.Wheel(ADelta: Integer; AKeys: WPARAM; AParam: LPARAM);
var
  P: TPoint;
  X, Y: Single;
  Hit: TLMXControl;
  Steps: Integer;
begin
  // Há mouses e touchpads que mandam um pedaço do passo de cada vez
  if (FWheel > 0) <> (ADelta > 0) then
    FWheel := 0;
  Inc(FWheel, ADelta);
  Steps := FWheel div WHEEL_DELTA;
  Dec(FWheel, Steps * WHEEL_DELTA);
  P.X := SmallInt(LoWord(DWORD(AParam)));
  P.Y := SmallInt(HiWord(DWORD(AParam)));
  ScreenToClient(FHandle, P);
  X := P.X / FScale;
  Y := P.Y / FScale;
  Hit := ControlAt(X, Y);
  while Hit <> nil do
  begin
    if Hit.IsEnabled then
    begin
      Target(Hit);
      // O evento vem a cada movimento, mesmo que ainda não complete um passo
      if Hit.DoMouseWheel(ShiftState(LoWord(DWORD(AKeys))), ADelta, X, Y) or (FTarget <> Hit)
        or (Steps <> 0) and Hit.MouseWheel(-Steps) then
        Exit;
    end;
    X := X + Hit.Left;
    Y := Y + Hit.Top;
    Hit := Hit.Parent;
  end;
end;

function TLMXForm.SetPointer: Boolean;
var
  P: TPoint;
  X, Y: Single;
  Hit: TLMXControl;
  Shape: TCursor;
  Arrow: PChar;
begin
  GetCursorPos(P);
  ScreenToClient(FHandle, P);
  X := P.X / FScale;
  Y := P.Y / FScale;
  Hit := ControlAt(X, Y);
  Result := Hit.IsEnabled;
  if not Result then
    Exit;
  Shape := Hit.CursorAt(X, Y);
  Arrow := IDC_ARROW;
  case Shape of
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

procedure TLMXForm.Key(ACode: WPARAM);
var
  Shift, Control: Boolean;

  procedure Send(AKey: TLMXKey);
  begin
    if FFocused <> nil then
      FFocused.KeyDown(AKey, Shift);
  end;

  { O Enter e o Esc vão também para o botão Default ou Cancel, se o controle não ficar com eles }
  procedure SendAnswer(AKey: TLMXKey);
  var
    Taken: Boolean;
  begin
    Taken := (FFocused <> nil) and FFocused.WantsKey(AKey);
    Send(AKey);
    if not Taken then
      ClickAnswer(Self, AKey);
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
    VK_ESCAPE: SendAnswer(lkEscape);
    VK_F2: Send(lkF2);
    VK_RETURN: SendAnswer(lkEnter);
    Ord('A'): if Control then Send(lkAll);
    Ord('C'): if Control then Send(lkCopy);
    Ord('X'): if Control then Send(lkCut);
    Ord('V'): if Control then Send(lkPaste);
  end;
end;

{ O OnKeyDown ou o OnKeyUp do formulário e do controle. Falso: um deles ficou com a tecla }
function TLMXForm.KeyEvent(var AKey: Word; AUp: Boolean): Boolean;
var
  Shift: TShiftState;
  Old, Taker: TLMXControl;

  procedure Send(AControl: TLMXControl);
  begin
    if AUp then
      AControl.DoKeyUp(AKey, Shift)
    else
      AControl.DoKeyDown(AKey, Shift);
  end;

begin
  Shift := ShiftState(0);
  Old := FFocused;
  if FKeyPreview or (FFocused = nil) then
    Send(Self);
  if (AKey <> 0) and (FFocused <> nil) and (FFocused = Old) then
  begin
    Taker := FFocused.KeyTarget;
    Send(Taker);
  end;
  // Com o foco em outro lugar, a tecla faria nele o que era para este
  Result := (AKey <> 0) and (FFocused = Old);
end;

{ Uma letra ou, abaixo de 32, uma tecla como o Enter, que já fez o que tinha que fazer em Key }
procedure TLMXForm.Typed(AText: UnicodeString);
var
  Old: TLMXControl;
begin
  Old := FFocused;
  if FKeyPreview or (FFocused = nil) then
    DoKeyPress(AText);
  if (FFocused = nil) or (FFocused <> Old) then
    Exit;
  FFocused.KeyTarget.DoKeyPress(AText);
  if (AText <> '') and (FFocused <> nil) and (FFocused = Old) and (Ord(AText[1]) >= 32)
    and (Ord(AText[1]) <> 127) then
    FFocused.KeyText(AText);
end;

function CanTake(AControl: TLMXControl): Boolean;
begin
  Result := AControl.CanFocus and AControl.IsVisible and AControl.IsEnabled;
end;

function TLMXForm.ClickAnswer(AParent: TLMXControl; AKey: TLMXKey): Boolean;
var
  I: Integer;
  Child: TLMXControl;
begin
  for I := 0 to AParent.ChildCount - 1 do
  begin
    Child := AParent.Children[I];
    if not Child.IsVisible or not Child.IsEnabled then
      Continue;
    if Child.Answers(AKey) then
    begin
      Child.Click;
      Exit(True);
    end;
    if ClickAnswer(Child, AKey) then
      Exit(True);
  end;
  Result := False;
end;

procedure TLMXForm.CollectFocusable(AParent: TLMXControl; AList: TFPList);
var
  I: Integer;
  List: TFPList;
  Child: TLMXControl;
begin
  List := AParent.TabChildren;
  try
    for I := 0 to List.Count - 1 do
    begin
      Child := TLMXControl(List[I]);
      // O atual entra mesmo que não possa mais ter o foco: é dele que se acha o próximo
      if (Child = FFocused) or CanTake(Child) and Child.TabStop then
        AList.Add(Child);
      CollectFocusable(Child, AList);
    end;
  finally
    List.Free;
  end;
end;

procedure TLMXForm.FocusNext(AStep: Integer);
var
  List: TFPList;
  I: Integer;
  Next: TLMXControl;
begin
  List := TFPList.Create;
  try
    CollectFocusable(Self, List);
    if List.Count = 0 then
      Exit;
    I := List.IndexOf(FFocused);
    if (I < 0) and (AStep < 0) then
      I := 0;
    Next := TLMXControl(List[(I + AStep + List.Count) mod List.Count]);
    if not CanTake(Next) then
      Next := nil;
    Focus(Next);
  finally
    List.Free;
  end;
end;

procedure TLMXForm.FocusControl(AControl: TLMXControl);
begin
  if (AControl = nil) or (AControl.IsVisible and AControl.IsEnabled) then
    Focus(AControl);
end;

{ AControl foi escondido ou desabilitado }
procedure TLMXForm.Leaving(AControl: TLMXControl);

  function Inside(AInner: TLMXControl): Boolean;
  begin
    while (AInner <> nil) and (AInner <> AControl) do
      AInner := AInner.Parent;
    Result := AInner <> nil;
  end;

begin
  if Inside(FCaptured) then
  begin
    FCaptured := nil;
    ReleaseCapture;
  end;
  if Inside(FClicked) then
    FClicked := nil;
  if Inside(FHover) then
    SetHover(nil);
  if Inside(FFocused) then
    FocusNext(1);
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
procedure TLMXForm.ShowTip(const AText: String);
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

procedure TLMXForm.Redraw;
begin
  // Qualquer mudança deixa o cursor aceso, para ele não sumir enquanto se digita
  FCaretShown := True;
  if FHandle = 0 then
    Exit;
  SetTimer(FHandle, CaretTimer, 530, nil);
  InvalidateRect(FHandle, nil, False);
end;

procedure TLMXForm.Focus(AControl: TLMXControl);
begin
  if (FFocused <> nil) and (FFocused <> AControl) then
    FFocused.FocusLeft;
  if not FMoving then
    FHeld := FFocused;
  FFocused := AControl;
  // O controle pode ser de outro dono, e sair sem o formulário saber
  if (AControl <> nil) and (AControl <> Self) then
    AControl.FreeNotification(Self);
  Redraw;
  // Um evento do foco escolheu outro controle: quem o chamou segue para ele
  if not FMoving then
    MoveFocus;
end;

{ Chama o OnExit e o OnEnter, um passo de cada vez, até quem tem o foco. Um painel também os
  recebe, quando o foco entra nele ou sai. Cada evento pode mudar o destino }
procedure TLMXForm.MoveFocus;
var
  Goal, Next: TLMXControl;

  function Inside(AInner, AOuter: TLMXControl): Boolean;
  begin
    while (AInner <> nil) and (AInner <> AOuter) do
      AInner := AInner.Parent;
    Result := AInner <> nil;
  end;

begin
  FMoving := True;
  try
    while True do
    begin
      Goal := FFocused;
      if Goal = nil then
        Goal := Self;
      if Goal = FEntered then
        Exit;
      if (FEntered <> Self) and not Inside(Goal, FEntered) then
      begin
        Next := FEntered;
        FEntered := Next.Parent;
        if FEntered = nil then
          FEntered := Self;
        try
          Next.DoExit;
        except
          // O foco fica onde estava, se ele ainda pode ficar lá
          if (FHeld <> nil) and CanTake(FHeld) then
          begin
            FFocused := FHeld;
            FEntered := FHeld;
            Redraw;
          end;
          raise;
        end;
      end
      else
      begin
        Next := Goal;
        while (Next.Parent <> nil) and (Next.Parent <> FEntered) do
          Next := Next.Parent;
        // Fora do formulário não há um caminho até ele
        if Next.Parent = nil then
          Next := Goal;
        FEntered := Next;
        if Next <> Self then
          Next.FreeNotification(Self);
        Next.DoEnter;
      end;
    end;
  finally
    FMoving := False;
    FHeld := nil;
  end;
end;

function TLMXForm.GetFocused: TLMXControl;
begin
  Result := FFocused;
end;

function TLMXForm.CaretShown: Boolean;
begin
  Result := FCaretShown;
end;

function TLMXForm.Measure: ILMXCanvas;
begin
  NeedSurface;
  Result := FSurface;
end;

procedure TLMXForm.CopyText(const AText: UnicodeString);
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

function TLMXForm.PasteText: UnicodeString;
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

function TLMXForm.Confirm(const AText: String): Boolean;
begin
  Result := MessageBoxW(FHandle, PWideChar(UTF8Decode(AText)), PWideChar(UTF8Decode(Application.Title)),
    MB_YESNO or MB_ICONQUESTION) = IDYES;
end;

function TLMXForm.HandleMessage(AMessage: UINT; AWParam: WPARAM; ALParam: LPARAM;
  out AResult: LRESULT): Boolean;
var
  Text: UnicodeString;
  Code: Word;
  Lost: TLMXControl;
begin
  Result := True;
  AResult := 0;
  case AMessage of
    WM_PAINT: PaintWindow;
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
      if (FCaptured <> nil) and (HWND(ALParam) <> FHandle) then
      begin
        Lost := FCaptured;
        FCaptured := nil;
        FClicked := nil;
        Lost.MouseCancel;
      end;
    WM_MOUSELEAVE:
    begin
      ShowTip('');
      SetHover(nil);
    end;
    WM_MOUSEWHEEL: Wheel(SmallInt(HiWord(DWORD(AWParam))), AWParam, ALParam);
    WM_SETCURSOR:
      if (LoWord(DWORD(ALParam)) = HTCLIENT) and SetPointer then
        AResult := 1
      else
        Result := False;
    WM_KEYDOWN, WM_SYSKEYDOWN:
    begin
      FSkipChar := False;
      Code := AWParam;
      if not KeyEvent(Code, False) then
      begin
        FSkipChar := True;
        Exit;
      end;
      // Com outra tecla no lugar, a letra desta não vale mais
      FSkipChar := Code <> AWParam;
      if AMessage = WM_KEYDOWN then
      begin
        // Segurar o Enter que abriu um formulário não pode fechá-lo
        if not ((Code = VK_RETURN) or (Code = VK_ESCAPE)) or (ALParam and $40000000 = 0) then
          Key(Code);
      end
      else
        // Alt+F4 e os outros do Windows
        Result := FSkipChar;
    end;
    WM_KEYUP, WM_SYSKEYUP:
    begin
      Code := AWParam;
      if KeyEvent(Code, True) then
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
      Typed(Text);
    end;
    WM_ACTIVATE:
    begin
      if csDestroying in ComponentState then
        Exit(False);
      if LoWord(DWORD(AWParam)) = WA_INACTIVE then
      begin
        if Assigned(FOnDeactivate) then
          FOnDeactivate(Self);
      end
      else if Assigned(FOnActivate) then
        FOnActivate(Self);
      // O Windows dá o teclado à janela
      Result := False;
    end;
    WM_TIMER:
    begin
      FCaretShown := not FCaretShown;
      InvalidateRect(FHandle, nil, False);
    end;
    WM_SIZE:
    begin
      WindowResized;
      InvalidateRect(FHandle, nil, False);
    end;
    WM_GETMINMAXINFO: LimitWindow(PMinMaxInfo(ALParam));
    WM_DPICHANGED:
    begin
      FScale := LoWord(DWORD(AWParam)) / 96;
      ResizeWindow(PRect(ALParam));
    end;
    WM_CLOSE: CloseWindow;
    WM_LMXRELEASE: Free;
    WM_LMXENDMODAL: EndModal;
    WM_DESTROY:
    begin
      KillTimer(FHandle, CaretTimer);
      FHandle := 0;
      // O Windows a destrói junto com a dona
      FTip := 0;
      FTipText := '';
      FReady := False;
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
  Application := TLMXApplication.Create(nil);
  AddExitProc(@FreeForms);

finalization
  UnregisterFindGlobalComponentProc(@FindRoot);
  FreeAndNil(Application);
end.
