unit LMX.Forms;

{$mode objfpc}{$H+}

{
  A janela e o programa do LMX, sem LCL. TLMXForm é uma janela do sistema que desenha a árvore
  de controles; Application a cria, mostra a primeira e atende os eventos. O que muda de um
  sistema para outro fica em LMX.Platform.
}

interface

uses
  Classes, SysUtils, Types, Math, LMX.Canvas, LMX.Skia.Canvas, LMX.Graphics, LMX.Controls,
  LMX.Platform;

type
  TCloseAction = (caNone, caHide, caFree, caMinimize);
  TCloseEvent = procedure(Sender: TObject; var CloseAction: TCloseAction) of object;
  TCloseQueryEvent = procedure(Sender: TObject; var CanClose: Boolean) of object;

  { TLMXForm }

  TLMXForm = class(TLMXControl, ILMXHost, ILMXWindowOwner)
  private
    FWindow: TLMXWindow;
    FSurface: ILMXCanvas;
    FWhole: Boolean;        // o próximo desenho precisa ser da janela toda
    FFocused, FHover, FCaptured: TLMXControl;
    FEntered: TLMXControl;  // o último que recebeu o OnEnter. O formulário: nenhum
    FHeld: TLMXControl;     // o de antes, enquanto o foco anda
    FClicked: TLMXControl;  // onde o botão esquerdo desceu
    FTarget: TLMXControl;   // quem está recebendo um evento: fica nil se ele for liberado
    FMoving: Boolean;       // os eventos do foco estão sendo chamados
    FSilent: Boolean;       // o mouse está sobre um desabilitado
    FKeyPreview: Boolean;
    FModal, FEnded: Boolean;  // dentro do ShowModal, e ele já pode terminar
    FModalResult: TModalResult;
    FOwnerWindow: PtrUInt;    // a janela que fica atrás desta no ShowModal
    FCaretShown: Boolean;
    FWheel: Integer;
    FFrameMs: Double;
    FReady: Boolean; // a janela já tem o tamanho do formulário, e passa a mandar nele
    FSizing: Boolean;
    FOnCreate, FOnShow, FOnDestroy, FOnHide, FOnActivate, FOnDeactivate: TNotifyEvent;
    FOnClose: TCloseEvent;
    FOnCloseQuery: TCloseQueryEvent;
    function GetClientWidth: Integer;
    function GetClientHeight: Integer;
    procedure SetClientWidth(AValue: Integer);
    procedure SetClientHeight(AValue: Integer);
    procedure NeedSurface;
    procedure ResizeWindow;
    procedure RedrawPlace(AControl: TLMXControl);
    procedure SetHover(AControl: TLMXControl);
    function Target(AControl: TLMXControl): TLMXControl;
    procedure MoveFocus;
    function KeyEvent(var AKey: Word; AShift: TShiftState; AUp: Boolean): Boolean;
    procedure EndModal;
    function ClickAnswer(AParent: TLMXControl; AKey: TLMXKey): Boolean;
    procedure SetModalResult(AValue: TModalResult);
    procedure Key(ACode: Word; AShift: TShiftState);
    procedure FocusNext(AStep: Integer);
    procedure CollectFocusable(AParent: TLMXControl; AList: TFPList);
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
    function GetHandle: PtrUInt;
    function GetScale: Single;
    function GetBits: Pointer;
    function GetPixelWidth: Integer;
    function GetPixelHeight: Integer;
    // ILMXHost
    procedure Redraw;
    procedure RedrawControl(AControl: TLMXControl);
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
    // A janela no sistema, ou zero enquanto ela não existe
    property Handle: PtrUInt read GetHandle;
    property Scale: Single read GetScale;
    // O último desenho: BGRA, de cima para baixo
    property Bits: Pointer read GetBits;
    property PixelWidth: Integer read GetPixelWidth;
    property PixelHeight: Integer read GetPixelHeight;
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
    function GetTitle: String;
    procedure SetTitle(const AValue: String);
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
    property Title: String read GetTitle write SetTitle;
  end;

var
  Application: TLMXApplication;

procedure ShowMessage(const AText: String);

implementation

uses
  {$ifdef WINDOWS}
  LMX.Platform.Windows,
  {$else}
  LMX.Platform.Linux,
  {$endif}
  LMX.Keys;

const
  FormColor = $FFF3F3F3;
  FormData = PChar(10);  // o RT_RCDATA
  WheelStep = 120;

type
  { Pula o que só existe no TForm, como LCLVersion }
  TSkipper = class
    procedure PropertyNotFound(AReader: TReader; AInstance: TPersistent;
      var APropName: String; AIsPath: Boolean; var AHandled, ASkip: Boolean);
  end;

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

procedure ShowMessage(const AText: String);
begin
  LMXPlatform.ShowMessage(AText);
end;

{ TLMXApplication }

procedure TLMXApplication.Initialize;
begin
  if Title = '' then
    Title := ChangeFileExt(ExtractFileName(LMXPlatform.ProgramFile), '');
end;

function TLMXApplication.GetTitle: String;
begin
  Result := LMXPlatform.Title;
end;

procedure TLMXApplication.SetTitle(const AValue: String);
begin
  LMXPlatform.Title := AValue;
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
begin
  if FMainForm = nil then
    Exit;
  FMainForm.Show;
  while LMXPlatform.NextEvent do;
end;

procedure TLMXApplication.Terminate;
begin
  LMXPlatform.Quit;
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
  FWindow := LMXPlatform.NewWindow(Self);
  SetBounds(300, 200, 480, 320);
  if FindResource(HInstance, PChar(UpperCase(ClassName)), FormData) = 0 then
  begin
    if Assigned(FOnCreate) then
      FOnCreate(Self);
    Exit;
  end;
  Stream := TResourceStream.Create(HInstance, UpperCase(ClassName), FormData);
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
  FSurface := nil;
  FreeAndNil(FWindow);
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
  if Handle <> 0 then
    FWindow.SetTitle(AValue);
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
begin
  if Handle = 0 then
  begin
    FWindow.Open(Caption, Left, Top, FOwnerWindow);
    ResizeWindow;
    FReady := True;
    ResizeTree;
  end;
  if Assigned(FOnShow) then
    FOnShow(Self);
  // O OnCreate ou o OnShow podem ter escolhido outro
  if FFocused = nil then
    FocusNext(1);
  FWindow.Show;
end;

procedure TLMXForm.Hide;
begin
  if not FWindow.Visible then
    Exit;
  FWindow.Hide;
  if Assigned(FOnHide) then
    FOnHide(Self);
end;

procedure TLMXForm.Close;
begin
  if Handle <> 0 then
    FWindow.PostClose;
end;

procedure TLMXForm.Release;
begin
  if Handle <> 0 then
    FWindow.Post(ltRelease)
  else
    Free;
end;

procedure TLMXForm.WindowClose;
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
    caMinimize: FWindow.Minimize;
  else
    if Self = Application.MainForm then
      // O WindowGone encerra o programa
      FWindow.Close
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
    ResizeWindow;
end;

{ A pessoa mudou o tamanho da janela: os controles acompanham }
procedure TLMXForm.WindowResized;
var
  Client: TSize;
begin
  if not FReady or FSizing or FWindow.Minimized then
    Exit;
  Client := FWindow.ClientSize;
  FSizing := True;
  try
    SetBounds(Left, Top, Max(Round(Client.cx / Scale), 1), Max(Round(Client.cy / Scale), 1));
  finally
    FSizing := False;
  end;
end;

procedure TLMXForm.WindowLimits(out AMin, AMax: TPoint);
begin
  AMin := Point(0, 0);
  AMax := Point(0, 0);
  if not FReady then
    Exit;
  with Constraints do
  begin
    AMin := Point(Round(MinWidth * Scale), Round(MinHeight * Scale));
    AMax := Point(Round(MaxWidth * Scale), Round(MaxHeight * Scale));
  end;
end;

procedure TLMXForm.ResizeWindow;
begin
  FWindow.Resize(Round(Width * Scale), Round(Height * Scale));
  // A escala pode ser outra
  FSurface := nil;
  Redraw;
end;

procedure TLMXForm.WindowScaled;
begin
  ResizeWindow;
end;

function TLMXForm.GetHandle: PtrUInt;
begin
  if FWindow = nil then
    Result := 0
  else
    Result := FWindow.Handle;
end;

function TLMXForm.GetScale: Single;
begin
  Result := FWindow.Scale;
end;

function TLMXForm.GetBits: Pointer;
begin
  Result := FWindow.Bits;
end;

function TLMXForm.GetPixelWidth: Integer;
begin
  Result := FWindow.PixelWidth;
end;

function TLMXForm.GetPixelHeight: Integer;
begin
  Result := FWindow.PixelHeight;
end;

procedure TLMXForm.NeedSurface;
begin
  // Uma imagem nova vem vazia: o próximo desenho é inteiro
  if FWindow.NeedBits or (FSurface = nil) then
  begin
    FSurface := LMXCreateSurface(Bits, PixelWidth, PixelHeight, PixelWidth * 4, Scale);
    FWhole := True;
  end;
end;

{ Desenha só AArea, um pouco maior: as bordas dela caem em pontos inteiros nas duas medidas, a da
  tela e a do formulário. Assim o desenho fica igual ao inteiro }
procedure TLMXForm.WindowPaint(const AArea: TRect);
var
  Start: Double;
  Step, Dpi, Rest, Left_, Top_, Right_, Bottom_: Integer;

  procedure Snap(AFrom, ATo: Integer; out AFirst, ALast: Integer);
  begin
    AFirst := Floor(AFrom / Scale / Step) * Step;
    ALast := Ceil(ATo / Scale / Step) * Step;
  end;

begin
  Start := LMXPlatform.Milliseconds;
  NeedSurface;
  Dpi := Round(Scale * 96);
  Step := 96;
  Rest := Dpi mod Step;
  // O maior divisor comum
  while Rest <> 0 do
  begin
    Dpi := Step;
    Step := Rest;
    Rest := Dpi mod Step;
  end;
  Step := 96 div Step;
  if FWhole or (AArea.Right <= AArea.Left) or (AArea.Bottom <= AArea.Top) then
  begin
    FWhole := False;
    PaintTree(FSurface);
  end
  else
  begin
    Snap(AArea.Left, AArea.Right, Left_, Right_);
    Snap(AArea.Top, AArea.Bottom, Top_, Bottom_);
    FSurface.Save;
    try
      FSurface.ClipRect(LMXRect(Left_, Top_, Right_, Bottom_));
      PaintTree(FSurface);
    finally
      FSurface.Restore;
    end;
  end;
  FFrameMs := LMXPlatform.Milliseconds - Start;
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

function TLMXForm.ShowModal: Integer;
var
  Stopped: TObject;
  Behind: PtrUInt;
begin
  if FModal or FWindow.Visible then
    raise EInvalidOperation.CreateFmt('%s já está aberto.', [Name]);
  Behind := LMXPlatform.ActiveWindow;
  if (Behind = 0) and (Application.MainForm <> nil) and (Application.MainForm <> Self) then
    Behind := Application.MainForm.Handle;
  Stopped := nil;
  FModal := True;
  FEnded := False;
  FModalResult := mrNone;
  try
    Stopped := LMXPlatform.StopWindows;
    FOwnerWindow := Behind;
    if Handle <> 0 then
      FWindow.SetBehind(Behind);
    Show;
    while Handle <> 0 do
    begin
      if FModalResult <> mrNone then
      begin
        // Por um evento, um erro no OnClose aparece como os outros
        FWindow.Send(ltEndModal);
        if FEnded then
          Break;
        FModalResult := mrNone;
      end;
      if not LMXPlatform.NextEvent then
      begin
        // O programa está terminando: o Run também precisa saber
        LMXPlatform.Quit;
        Break;
      end;
    end;
    if FModalResult = mrNone then
      FModalResult := mrCancel;
    Result := FModalResult;
  finally
    // Antes de esconder: senão o sistema ativaria a janela de outro programa
    if Stopped <> nil then
      LMXPlatform.ResumeWindows(Stopped);
    FModal := False;
    FOwnerWindow := 0;
    Hide;
    if Handle <> 0 then
      FWindow.SetBehind(0);
    if Behind <> 0 then
      LMXPlatform.Activate(Behind);
  end;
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

procedure TLMXForm.WindowMouse(AAction: TLMXMouseAction; AButton: TMouseButton; AShift: TShiftState;
  ADouble, AHeld: Boolean; AX, AY: Integer);
var
  X, Y: Single;
  Hit, Up: TLMXControl;
begin
  X := AX / Scale;
  Y := AY / Scale;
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
    FWindow.Tip(Hit.ShownHint);
    // Um desabilitado segura o mouse, e não faz nada com ele
    FSilent := not Hit.IsEnabled;
    if FSilent then
      Hit := Self;
  end;
  SetHover(Hit);
  if FHover <> Hit then
    Exit;
  ADouble := ADouble and Hit.TakesDblClick;
  if ADouble then
    Include(AShift, ssDouble);
  case AAction of
    maDown:
    begin
      Target(Hit);
      if AButton = mbLeft then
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
      FWindow.Capture(True);
      if FSilent then
        Exit;
      if AButton = mbLeft then
      begin
        Hit.MouseDown(X, Y, ssShift in AShift);
        if FTarget <> Hit then
          Exit;
        if not ADouble and Hit.Clickable and (FCaptured = Hit) then
          FClicked := Hit;
      end;
      Hit.DoMouseDown(AButton, AShift, X, Y);
      if ADouble and (AButton = mbLeft) and (FTarget = Hit) and Hit.Clickable then
        Hit.DblClick;
    end;
    maUp:
    begin
      Target(Hit);
      // Antes de soltar: o clique pode fechar a janela
      if not AHeld then
      begin
        FCaptured := nil;
        FWindow.Capture(False);
      end;
      if FSilent then
        Exit;
      if AButton = mbLeft then
      begin
        Up := FClicked;
        FClicked := nil;
        Hit.MouseUp(X, Y);
        if (Up = Hit) and (X >= 0) and (Y >= 0) and (X < Hit.Width) and (Y < Hit.Height) then
          Hit.Click;
      end;
      if FTarget = Hit then
        Hit.DoMouseUp(AButton, AShift, X, Y);
    end;
  else
    if FSilent then
      Exit;
    Target(Hit);
    Hit.MouseMove(X, Y);
    if FTarget = Hit then
      Hit.DoMouseMove(AShift, X, Y);
  end;
end;

{ A roda vai para quem está debaixo do mouse, e não para quem tem o foco }
procedure TLMXForm.WindowWheel(ADelta: Integer; AShift: TShiftState; AX, AY: Integer);
var
  X, Y: Single;
  Hit: TLMXControl;
  Steps: Integer;
begin
  // Há mouses e touchpads que mandam um pedaço do passo de cada vez
  if (FWheel > 0) <> (ADelta > 0) then
    FWheel := 0;
  Inc(FWheel, ADelta);
  Steps := FWheel div WheelStep;
  Dec(FWheel, Steps * WheelStep);
  X := AX / Scale;
  Y := AY / Scale;
  Hit := ControlAt(X, Y);
  while Hit <> nil do
  begin
    if Hit.IsEnabled then
    begin
      Target(Hit);
      // O evento vem a cada movimento, mesmo que ainda não complete um passo
      if Hit.DoMouseWheel(AShift, ADelta, X, Y) or (FTarget <> Hit)
        or (Steps <> 0) and Hit.MouseWheel(-Steps) then
        Exit;
    end;
    X := X + Hit.Left;
    Y := Y + Hit.Top;
    Hit := Hit.Parent;
  end;
end;

procedure TLMXForm.WindowLeave;
begin
  SetHover(nil);
end;

procedure TLMXForm.WindowCancel;
var
  Lost: TLMXControl;
begin
  if FCaptured = nil then
    Exit;
  Lost := FCaptured;
  FCaptured := nil;
  FClicked := nil;
  Lost.MouseCancel;
end;

function TLMXForm.WindowCursor(AX, AY: Integer): TCursor;
var
  X, Y: Single;
  Hit: TLMXControl;
begin
  X := AX / Scale;
  Y := AY / Scale;
  Hit := ControlAt(X, Y);
  Result := crDefault;
  if Hit.IsEnabled then
    Result := Hit.CursorAt(X, Y);
end;

procedure TLMXForm.Key(ACode: Word; AShift: TShiftState);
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
  Shift := ssShift in AShift;
  // AltGr chega como Ctrl com Alt, e escreve
  Control := (ssCtrl in AShift) and not (ssAlt in AShift);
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
function TLMXForm.KeyEvent(var AKey: Word; AShift: TShiftState; AUp: Boolean): Boolean;
var
  Old, Taker: TLMXControl;

  procedure Send(AControl: TLMXControl);
  begin
    if AUp then
      AControl.DoKeyUp(AKey, AShift)
    else
      AControl.DoKeyDown(AKey, AShift);
  end;

begin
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

function TLMXForm.WindowKeyDown(var AKey: Word; AShift: TShiftState;
  ASystem, ARepeated: Boolean): Boolean;
begin
  Result := KeyEvent(AKey, AShift, False);
  // Segurar o Enter que abriu um formulário não pode fechá-lo
  if Result and not ASystem and not (((AKey = VK_RETURN) or (AKey = VK_ESCAPE)) and ARepeated) then
    Key(AKey, AShift);
end;

function TLMXForm.WindowKeyUp(var AKey: Word; AShift: TShiftState): Boolean;
begin
  Result := KeyEvent(AKey, AShift, True);
end;

{ Uma letra ou, abaixo de 32, uma tecla como o Enter, que já fez o que tinha que fazer em Key }
procedure TLMXForm.WindowText(const AText: UnicodeString);
var
  Old: TLMXControl;
  Text: UnicodeString;
begin
  Text := AText;
  Old := FFocused;
  if FKeyPreview or (FFocused = nil) then
    DoKeyPress(Text);
  if (FFocused = nil) or (FFocused <> Old) then
    Exit;
  FFocused.KeyTarget.DoKeyPress(Text);
  if (Text <> '') and (FFocused <> nil) and (FFocused = Old) and (Ord(Text[1]) >= 32)
    and (Ord(Text[1]) <> 127) then
    FFocused.KeyText(Text);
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
    FWindow.Capture(False);
  end;
  if Inside(FClicked) then
    FClicked := nil;
  if Inside(FHover) then
    SetHover(nil);
  if Inside(FFocused) then
    FocusNext(1);
end;

procedure TLMXForm.Redraw;
begin
  // Qualquer mudança deixa o cursor aceso, para ele não sumir enquanto se digita
  FCaretShown := True;
  if Handle = 0 then
    Exit;
  FWindow.StartBlink;
  FWhole := True;
  FWindow.Redraw(Rect(0, 0, FWindow.ClientSize.cx, FWindow.ClientSize.cy));
end;

procedure TLMXForm.RedrawControl(AControl: TLMXControl);
begin
  if Handle = 0 then
    Exit;
  // O cursor de texto é de quem tem o foco: os outros não mexem com ele
  if AControl = FFocused then
  begin
    FCaretShown := True;
    FWindow.StartBlink;
  end;
  RedrawPlace(AControl);
end;

{ O lugar de um controle que desenha só dentro dele }
procedure TLMXForm.RedrawPlace(AControl: TLMXControl);
var
  X, Y: Integer;
  Up: TLMXControl;
begin
  X := 0;
  Y := 0;
  Up := AControl;
  while (Up <> nil) and (Up <> Self) do
  begin
    Inc(X, Up.Left);
    Inc(Y, Up.Top);
    Up := Up.Parent;
  end;
  FWindow.Redraw(Rect(Floor(X * Scale), Floor(Y * Scale), Ceil((X + AControl.Width) * Scale),
    Ceil((Y + AControl.Height) * Scale)));
end;

procedure TLMXForm.Focus(AControl: TLMXControl);
var
  Old: TLMXControl;
begin
  Old := FFocused;
  if (FFocused <> nil) and (FFocused <> AControl) then
    FFocused.FocusLeft;
  if not FMoving then
    FHeld := FFocused;
  FFocused := AControl;
  // O controle pode ser de outro dono, e sair sem o formulário saber
  if (AControl <> nil) and (AControl <> Self) then
    AControl.FreeNotification(Self);
  if Old <> nil then
    RedrawControl(Old);
  if (AControl <> nil) and (AControl <> Old) then
    RedrawControl(AControl);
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
begin
  LMXPlatform.CopyText(Handle, AText);
end;

function TLMXForm.PasteText: UnicodeString;
begin
  Result := LMXPlatform.PasteText;
end;

function TLMXForm.Confirm(const AText: String): Boolean;
begin
  Result := LMXPlatform.Confirm(Handle, AText);
end;

procedure TLMXForm.WindowActive(AActive: Boolean);
begin
  if csDestroying in ComponentState then
    Exit;
  if AActive then
  begin
    if Assigned(FOnActivate) then
      FOnActivate(Self);
  end
  else if Assigned(FOnDeactivate) then
    FOnDeactivate(Self);
end;

{ O cursor de texto acende e apaga, e só o controle com o foco é desenhado }
procedure TLMXForm.WindowBlink;
begin
  FCaretShown := not FCaretShown;
  if FFocused <> nil then
    RedrawPlace(FFocused);
end;

procedure TLMXForm.WindowTask(ATask: TLMXTask);
begin
  case ATask of
    ltRelease: Free;
    ltEndModal: EndModal;
  end;
end;

procedure TLMXForm.WindowGone;
begin
  FReady := False;
  if (Application <> nil) and (Self = Application.MainForm) then
    LMXPlatform.Quit;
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
