unit PasCraftUIControls;

{$mode objfpc}{$H+}

{
  Controller: o botão e o painel personalizáveis.

  A imagem de cada um fica guardada e só é refeita quando algo muda. O que está dentro de um
  TPcPanel mostra o fundo dele nos cantos.
}

interface

uses
  Classes, SysUtils, Types, Controls, Graphics, ExtCtrls, Forms, LCLType, LMessages,
  PasCraftUIStyle, PasCraftUIPaint;

type

  { TPcControl }

  TPcControl = class(TCustomControl)
  private
    FRadius: Integer;
    FDirection: TPcDirection;
    FShadow: TPcShadow;
    FImage: TBitmap;
    FImageValid: Boolean;
    procedure SetRadius(AValue: Integer);
    procedure SetDirection(AValue: TPcDirection);
    procedure SetShadow(AValue: TPcShadow);
    procedure CMParentColorChanged(var AMessage: TLMessage); message CM_PARENTCOLORCHANGED;
    procedure CMEnabledChanged(var AMessage: TLMessage); message CM_ENABLEDCHANGED;
  protected
    procedure StyleChanged(Sender: TObject);
    procedure StateChanged; virtual;
    function CurrentLook: TPcPaintLook; virtual; abstract;
    procedure PaintBackground(ACanvas: TCanvas);
    procedure DrawContent; virtual;
    procedure Paint; override;
    procedure DoOnResize; override;
    procedure SetParent(AParent: TWinControl); override;
    procedure TextChanged; override;
    procedure ScaleStyle(AFactor: Double); virtual;
    procedure DoAutoAdjustLayout(const AMode: TLayoutAdjustmentPolicy;
      const AXProportion, AYProportion: Double); override;
    // Onde o componente aparece, sem a sombra
    function ShapeRect: TRect;
    property Radius: Integer read FRadius write SetRadius default 8;
    property GradientDirection: TPcDirection read FDirection write SetDirection
      default pdVertical;
    property Shadow: TPcShadow read FShadow write SetShadow;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure EraseBackground(DC: HDC); override;
    // A imagem pronta, com o fundo
    function RenderedImage: TBitmap;
  end;

  TPcState = (psNormal, psHover, psPressed, psDisabled);

  { TPcButton }

  TPcButton = class(TPcControl)
  private
    FLooks: array[TPcState] of TPcLook;
    FState: TPcState;
    FFrom, FLook: TPcPaintLook;
    FStarted: QWord;
    FTimer: TTimer;
    FDuration: Integer;
    FPicture: TPicture;
    FSpacing: Integer;
    FModalResult: TModalResult;
    FOver, FMouseDown, FKeyDown: Boolean;
    function GetLook(AIndex: Integer): TPcLook;
    procedure SetLook(AIndex: Integer; AValue: TPcLook);
    procedure SetPicture(AValue: TPicture);
    procedure SetSpacing(AValue: Integer);
    procedure SetDuration(AValue: Integer);
    procedure Animate(Sender: TObject);
    procedure LookChanged(Sender: TObject);
  protected
    procedure StateChanged; override;
    function CurrentLook: TPcPaintLook; override;
    procedure DrawContent; override;
    procedure ScaleStyle(AFactor: Double); override;
    procedure MouseEnter; override;
    procedure MouseLeave; override;
    procedure MouseDown(Button: TMouseButton; Shift: TShiftState; X, Y: Integer); override;
    procedure MouseUp(Button: TMouseButton; Shift: TShiftState; X, Y: Integer); override;
    procedure KeyDown(var Key: Word; Shift: TShiftState); override;
    procedure KeyUp(var Key: Word; Shift: TShiftState); override;
    procedure DoEnter; override;
    procedure DoExit; override;
    function DialogChar(var AMessage: TLMKey): Boolean; override;
    class function GetControlClassDefaultSize: TSize; override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure Click; override;
  published
    // A aparência em cada estado
    property Normal: TPcLook index 0 read GetLook write SetLook;
    property Hover: TPcLook index 1 read GetLook write SetLook;
    property Pressed: TPcLook index 2 read GetLook write SetLook;
    property Disabled: TPcLook index 3 read GetLook write SetLook;
    // Milissegundos para passar de um estado ao outro. 0: na hora
    property Duration: Integer read FDuration write SetDuration default 150;
    property Picture: TPicture read FPicture write SetPicture;
    // Entre a imagem e o texto
    property Spacing: Integer read FSpacing write SetSpacing default 6;
    property ModalResult: TModalResult read FModalResult write FModalResult default mrNone;
    property Radius;
    property GradientDirection;
    property Shadow;
    property Action;
    property Align;
    property Anchors;
    property BorderSpacing;
    property Caption;
    property Constraints;
    property Enabled;
    property Font;
    property ParentFont;
    property ParentShowHint;
    property PopupMenu;
    property ShowHint;
    property TabOrder;
    property TabStop default True;
    property Visible;
    property OnClick;
    property OnEnter;
    property OnExit;
    property OnKeyDown;
    property OnKeyUp;
    property OnMouseDown;
    property OnMouseEnter;
    property OnMouseLeave;
    property OnMouseMove;
    property OnMouseUp;
    property OnResize;
  end;

  { TPcPanel }

  TPcPanel = class(TPcControl)
  private
    FLook: TPcLook;
    FAlignment: TAlignment;
    procedure SetLook(AValue: TPcLook);
    procedure SetAlignment(AValue: TAlignment);
  protected
    function CurrentLook: TPcPaintLook; override;
    procedure DrawContent; override;
    procedure ScaleStyle(AFactor: Double); override;
    procedure AdjustClientRect(var ARect: TRect); override;
    class function GetControlClassDefaultSize: TSize; override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
  published
    property Look: TPcLook read FLook write SetLook;
    property Alignment: TAlignment read FAlignment write SetAlignment default taCenter;
    property Radius;
    property GradientDirection;
    property Shadow;
    property Align;
    property Anchors;
    property AutoSize;
    property BorderSpacing;
    property Caption;
    property ChildSizing;
    property Constraints;
    property Enabled;
    property Font;
    property ParentFont;
    property ParentShowHint;
    property PopupMenu;
    property ShowHint;
    property TabOrder;
    property TabStop default False;
    property Visible;
    property OnClick;
    property OnDblClick;
    property OnMouseDown;
    property OnMouseEnter;
    property OnMouseLeave;
    property OnMouseMove;
    property OnMouseUp;
    property OnResize;
  end;

implementation

uses
  Math;

{ TPcControl }

constructor TPcControl.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FShadow := TPcShadow.Create(@StyleChanged);
  FImage := TBitmap.Create;
  FRadius := 8;
  // O desenho cobre o componente inteiro: apagar antes só faria piscar
  ControlStyle := ControlStyle + [csOpaque];
  DoubleBuffered := True;
  with GetControlClassDefaultSize do
    SetInitialBounds(0, 0, CX, CY);
end;

destructor TPcControl.Destroy;
begin
  FreeAndNil(FImage);
  FreeAndNil(FShadow);
  inherited Destroy;
end;

procedure TPcControl.StyleChanged(Sender: TObject);
var
  I: Integer;
begin
  if csDestroying in ComponentState then
    Exit;
  FImageValid := False;
  Invalidate;
  // Os cantos do que está dentro mostram este fundo
  for I := 0 to ControlCount - 1 do
    if Controls[I] is TPcControl then
      TPcControl(Controls[I]).StyleChanged(Sender);
end;

procedure TPcControl.StateChanged;
begin
  StyleChanged(Self);
end;

procedure TPcControl.SetRadius(AValue: Integer);
begin
  AValue := Max(AValue, 0);
  if FRadius = AValue then
    Exit;
  FRadius := AValue;
  StyleChanged(Self);
end;

procedure TPcControl.SetDirection(AValue: TPcDirection);
begin
  if FDirection = AValue then
    Exit;
  FDirection := AValue;
  StyleChanged(Self);
end;

procedure TPcControl.SetShadow(AValue: TPcShadow);
begin
  FShadow.Assign(AValue);
end;

procedure TPcControl.CMParentColorChanged(var AMessage: TLMessage);
begin
  inherited;
  StyleChanged(Self);
end;

procedure TPcControl.CMEnabledChanged(var AMessage: TLMessage);
begin
  inherited;
  StateChanged;
end;

procedure TPcControl.DoOnResize;
begin
  inherited DoOnResize;
  StyleChanged(Self);
end;

procedure TPcControl.SetParent(AParent: TWinControl);
begin
  inherited SetParent(AParent);
  if AParent <> nil then
    StyleChanged(Self);
end;

procedure TPcControl.TextChanged;
begin
  inherited TextChanged;
  Invalidate;
end;

procedure TPcControl.ScaleStyle(AFactor: Double);
begin
  Radius := Round(FRadius * AFactor);
  FShadow.Scale(AFactor);
end;

procedure TPcControl.DoAutoAdjustLayout(const AMode: TLayoutAdjustmentPolicy;
  const AXProportion, AYProportion: Double);
begin
  inherited DoAutoAdjustLayout(AMode, AXProportion, AYProportion);
  if AMode in [lapAutoAdjustWithoutHorizontalScrolling, lapAutoAdjustForDPI] then
    ScaleStyle(AXProportion);
end;

function TPcControl.ShapeRect: TRect;
var
  Margins: TRect;
begin
  Margins := FShadow.Margins;
  Result := Rect(Margins.Left, Margins.Top, Width - Margins.Right, Height - Margins.Bottom);
end;

procedure TPcControl.EraseBackground(DC: HDC);
begin
  // Paint cobre tudo
end;

{ O que está atrás: o painel em que este componente está ou a cor do pai }
procedure TPcControl.PaintBackground(ACanvas: TCanvas);
begin
  if Parent is TPcControl then
    ACanvas.Draw(-Left, -Top, TPcControl(Parent).RenderedImage)
  else
  begin
    if Parent <> nil then
      ACanvas.Brush.Color := Parent.GetColorResolvingParent
    else
      ACanvas.Brush.Color := clBtnFace;
    ACanvas.FillRect(0, 0, Width, Height);
  end;
end;

function TPcControl.RenderedImage: TBitmap;
begin
  if not FImageValid or (FImage.Width <> Width) or (FImage.Height <> Height) then
  begin
    FImage.PixelFormat := pf24bit;
    FImage.SetSize(Max(Width, 1), Max(Height, 1));
    PaintBackground(FImage.Canvas);
    PaintShape(FImage, ShapeRect, FRadius, CurrentLook, FDirection, FShadow);
    FImageValid := True;
  end;
  Result := FImage;
end;

procedure TPcControl.DrawContent;
begin
end;

procedure TPcControl.Paint;
begin
  Canvas.Draw(0, 0, RenderedImage);
  Canvas.Font := Font;
  Canvas.Font.Color := CurrentLook.TextColor;
  Canvas.Brush.Style := bsClear;
  DrawContent;
  inherited Paint;
end;

{ TPcButton }

constructor TPcButton.Create(AOwner: TComponent);
begin
  FLooks[psNormal] := TPcLook.Create(@LookChanged, $00B9803D, $00A06A2C, $008A5A22, clWhite);
  FLooks[psHover] := TPcLook.Create(@LookChanged, $00CF9650, $00B67D3B, $00A06A2C, clWhite);
  FLooks[psPressed] := TPcLook.Create(@LookChanged, $008A5A22, $009C682C, $00704818, clWhite);
  FLooks[psDisabled] := TPcLook.Create(@LookChanged, $00D0D0D0, $00D0D0D0, $00C0C0C0, $00808080);
  FLook := FLooks[psNormal].ToPaint;
  FDuration := 150;
  FSpacing := 6;
  FPicture := TPicture.Create;
  FPicture.OnChange := @StyleChanged;
  inherited Create(AOwner);
  ControlStyle := ControlStyle + [csCaptureMouse] - [csDoubleClicks, csAcceptsControls];
  FTimer := TTimer.Create(nil);
  FTimer.Enabled := False;
  FTimer.Interval := 15;
  FTimer.OnTimer := @Animate;
  TabStop := True;
end;

destructor TPcButton.Destroy;
var
  State: TPcState;
begin
  FreeAndNil(FTimer);
  inherited Destroy;
  for State in TPcState do
    FreeAndNil(FLooks[State]);
  FreeAndNil(FPicture);
end;

class function TPcButton.GetControlClassDefaultSize: TSize;
begin
  Result.CX := 110;
  Result.CY := 36;
end;

function TPcButton.GetLook(AIndex: Integer): TPcLook;
begin
  Result := FLooks[TPcState(AIndex)];
end;

procedure TPcButton.SetLook(AIndex: Integer; AValue: TPcLook);
begin
  FLooks[TPcState(AIndex)].Assign(AValue);
end;

procedure TPcButton.SetPicture(AValue: TPicture);
begin
  FPicture.Assign(AValue);
end;

procedure TPcButton.SetSpacing(AValue: Integer);
begin
  if FSpacing = AValue then
    Exit;
  FSpacing := AValue;
  Invalidate;
end;

procedure TPcButton.SetDuration(AValue: Integer);
begin
  FDuration := Max(AValue, 0);
end;

procedure TPcButton.ScaleStyle(AFactor: Double);
var
  State: TPcState;
begin
  inherited ScaleStyle(AFactor);
  Spacing := Round(FSpacing * AFactor);
  for State in TPcState do
    FLooks[State].Scale(AFactor);
end;

{ Uma cor mudou, e não o estado: vale na hora }
procedure TPcButton.LookChanged(Sender: TObject);
begin
  if FTimer <> nil then
    FTimer.Enabled := False;
  FLook := FLooks[FState].ToPaint;
  StyleChanged(Sender);
end;

function TPcButton.CurrentLook: TPcPaintLook;
begin
  Result := FLook;
end;

procedure TPcButton.StateChanged;
var
  State: TPcState;
begin
  if FTimer = nil then
    Exit;
  if not IsEnabled then
    State := psDisabled
  else if FKeyDown or (FMouseDown and FOver) then
    State := psPressed
  else if FOver then
    State := psHover
  else
    State := psNormal;
  if State = FState then
    Exit;
  FState := State;
  // Parte da aparência de agora, mesmo no meio de outra animação
  FFrom := FLook;
  FStarted := GetTickCount64;
  FTimer.Enabled := (FDuration > 0) and HandleAllocated and
    (ComponentState * [csDesigning, csLoading] = []);
  if not FTimer.Enabled then
  begin
    FLook := FLooks[FState].ToPaint;
    StyleChanged(Self);
  end;
end;

procedure TPcButton.Animate(Sender: TObject);
var
  Amount: Single;
begin
  Amount := 1;
  if FDuration > 0 then
    Amount := Min((GetTickCount64 - FStarted) / FDuration, 1);
  if Amount >= 1 then
    FTimer.Enabled := False;
  // Rápido no começo e devagar no fim
  FLook := MixLooks(FFrom, FLooks[FState].ToPaint, 1 - Sqr(1 - Amount));
  StyleChanged(Self);
end;

procedure TPcButton.DrawContent;
var
  Shape: TRect;
  Style: TTextStyle;
  Size: TSize;
  X, ImageWidth: Integer;
  HasImage: Boolean;
begin
  Shape := ShapeRect;
  HasImage := (FPicture.Graphic <> nil) and not FPicture.Graphic.Empty;
  ImageWidth := 0;
  if HasImage then
  begin
    ImageWidth := FPicture.Width;
    if Caption <> '' then
      Inc(ImageWidth, FSpacing);
  end;
  Size := Canvas.TextExtent(StringReplace(Caption, '&', '', []));
  X := Shape.Left + (Shape.Right - Shape.Left - ImageWidth - Size.CX) div 2;
  if HasImage then
    Canvas.Draw(X, (Shape.Top + Shape.Bottom - FPicture.Height) div 2, FPicture.Graphic);
  Style := Canvas.TextStyle;
  Style.Alignment := taLeftJustify;
  Style.Layout := tlCenter;
  Style.ShowPrefix := True;
  Style.SingleLine := True;
  Style.Opaque := False;
  Canvas.TextRect(Shape, X + ImageWidth, Shape.Top, Caption, Style);
  if Focused and not (csDesigning in ComponentState) then
  begin
    InflateRect(Shape, -3, -3);
    Canvas.Pen.Color := FLook.TextColor;
    Canvas.Pen.Style := psDot;
    Canvas.RoundRect(Shape, FRadius, FRadius);
    Canvas.Pen.Style := psSolid;
  end;
end;

procedure TPcButton.MouseEnter;
begin
  inherited MouseEnter;
  FOver := True;
  StateChanged;
end;

procedure TPcButton.MouseLeave;
begin
  inherited MouseLeave;
  FOver := False;
  StateChanged;
end;

procedure TPcButton.MouseDown(Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
begin
  inherited MouseDown(Button, Shift, X, Y);
  if Button <> mbLeft then
    Exit;
  FOver := True;
  FMouseDown := True;
  if CanFocus and not Focused then
    SetFocus;
  StateChanged;
end;

procedure TPcButton.MouseUp(Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
begin
  inherited MouseUp(Button, Shift, X, Y);
  if Button <> mbLeft then
    Exit;
  FMouseDown := False;
  FOver := PtInRect(ClientRect, Point(X, Y));
  StateChanged;
end;

procedure TPcButton.KeyDown(var Key: Word; Shift: TShiftState);
begin
  inherited KeyDown(Key, Shift);
  if Key = VK_SPACE then
  begin
    FKeyDown := True;
    StateChanged;
  end
  else if Key = VK_RETURN then
  begin
    Key := 0;
    Click;
  end;
end;

procedure TPcButton.KeyUp(var Key: Word; Shift: TShiftState);
begin
  inherited KeyUp(Key, Shift);
  if (Key = VK_SPACE) and FKeyDown then
  begin
    FKeyDown := False;
    StateChanged;
    Click;
  end;
end;

procedure TPcButton.DoEnter;
begin
  inherited DoEnter;
  Invalidate;
end;

procedure TPcButton.DoExit;
begin
  FKeyDown := False;
  StateChanged;
  inherited DoExit;
  Invalidate;
end;

function TPcButton.DialogChar(var AMessage: TLMKey): Boolean;
begin
  if IsAccel(AMessage.CharCode, Caption) and CanFocus then
  begin
    SetFocus;
    Click;
    Exit(True);
  end;
  Result := inherited DialogChar(AMessage);
end;

procedure TPcButton.Click;
var
  Form: TCustomForm;
begin
  if FModalResult <> mrNone then
  begin
    Form := GetParentForm(Self);
    if Form <> nil then
      Form.ModalResult := FModalResult;
  end;
  inherited Click;
end;

{ TPcPanel }

constructor TPcPanel.Create(AOwner: TComponent);
begin
  FLook := TPcLook.Create(@StyleChanged, clWhite, $00F4F4F4, $00D0D0D0, $00404040);
  FAlignment := taCenter;
  inherited Create(AOwner);
  ControlStyle := ControlStyle + [csAcceptsControls];
  TabStop := False;
end;

destructor TPcPanel.Destroy;
begin
  inherited Destroy;
  FreeAndNil(FLook);
end;

class function TPcPanel.GetControlClassDefaultSize: TSize;
begin
  Result.CX := 200;
  Result.CY := 120;
end;

procedure TPcPanel.SetLook(AValue: TPcLook);
begin
  FLook.Assign(AValue);
end;

procedure TPcPanel.SetAlignment(AValue: TAlignment);
begin
  if FAlignment = AValue then
    Exit;
  FAlignment := AValue;
  Invalidate;
end;

function TPcPanel.CurrentLook: TPcPaintLook;
begin
  Result := FLook.ToPaint;
end;

procedure TPcPanel.ScaleStyle(AFactor: Double);
begin
  inherited ScaleStyle(AFactor);
  FLook.Scale(AFactor);
end;

{ O que se alinha dentro do painel não cobre a borda nem a sombra }
procedure TPcPanel.AdjustClientRect(var ARect: TRect);
var
  Margins: TRect;
begin
  inherited AdjustClientRect(ARect);
  Margins := FShadow.Margins;
  Inc(ARect.Left, Margins.Left + FLook.BorderWidth);
  Inc(ARect.Top, Margins.Top + FLook.BorderWidth);
  Dec(ARect.Right, Margins.Right + FLook.BorderWidth);
  Dec(ARect.Bottom, Margins.Bottom + FLook.BorderWidth);
end;

procedure TPcPanel.DrawContent;
var
  Shape: TRect;
  Style: TTextStyle;
begin
  Shape := ShapeRect;
  InflateRect(Shape, -Max(FLook.BorderWidth, FRadius div 2), 0);
  Style := Canvas.TextStyle;
  Style.Alignment := FAlignment;
  Style.Layout := tlCenter;
  Style.SingleLine := True;
  Style.Opaque := False;
  Canvas.TextRect(Shape, Shape.Left, Shape.Top, Caption, Style);
end;

end.
