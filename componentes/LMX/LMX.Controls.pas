unit LMX.Controls;

{$mode objfpc}{$H+}

{
  Os controles do LMX. Não são janelas do Windows nem usam a LCL: formam uma árvore, e a raiz
  (TLMXForm, ou o designer) manda desenhar tudo em uma superfície só.
}

interface

uses
  Classes, SysUtils, LMX.Canvas, LMX.Design;

type
  TLMXControl = class;

  { O que os controles pedem a quem os mostra. No designer não há ninguém }
  ILMXHost = interface
    ['{0C4B0B0B-5F0A-4C0E-8C55-1F1E6C9A7A02}']
    procedure Redraw;
    procedure Focus(AControl: TLMXControl);
    function Focused: TLMXControl;
    function CaretShown: Boolean;
    procedure CopyText(const AText: UnicodeString);
    function PasteText: UnicodeString;
    function Confirm(const AText: String): Boolean;
    // Medir texto fora do desenho, para achar a letra debaixo do mouse
    function Measure: ILMXCanvas;
  end;

  // lkFirst e lkLast: Ctrl+Home e Ctrl+End. lkDeleteRow: Ctrl+Delete
  TLMXKey = (lkLeft, lkRight, lkHome, lkEnd, lkBack, lkDelete, lkEnter, lkAll, lkCopy, lkCut,
    lkPaste, lkUp, lkDown, lkPageUp, lkPageDown, lkFirst, lkLast, lkInsert, lkDeleteRow, lkEscape,
    lkF2);

  TLMXCursor = (lcArrow, lcSizeWE);

  { TLMXControl }

  TLMXControl = class(TComponent, IPasCraftDesigned)
  private
    FParent: TLMXControl;
    FChildren: TFPList;
    FLeft, FTop, FWidth, FHeight: Integer;
    FCaption: String;
    FOnClick: TNotifyEvent;
    procedure SetParent(AValue: TLMXControl);
    procedure SetLeft(AValue: Integer);
    procedure SetTop(AValue: Integer);
    procedure SetWidth(AValue: Integer);
    procedure SetHeight(AValue: Integer);
    function GetChild(AIndex: Integer): TLMXControl;
    // IPasCraftDesigned
    procedure GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
    procedure SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
    function DesignParent: TComponent;
    function AddDesignChild(AChild: TComponent): Boolean;
    procedure DesignPaint(ABits: Pointer; AWidth, AHeight: Integer);
  protected
    function AcceptsDesignChildren: Boolean; virtual;
    // Como na LCL, um texto igual ao nome acompanha o nome: é assim que um botão novo nasce
    procedure SetName(const AValue: TComponentName); override;
    procedure SetCaption(const AValue: String); virtual;
    procedure SetParentComponent(AParent: TComponent); override;
    // O TComponent guarda a posição do ícone como Left e Top; aqui eles são de verdade
    procedure DefineProperties(AFiler: TFiler); override;
    procedure Paint(const ACanvas: ILMXCanvas); virtual;
    function Host: ILMXHost; virtual;
    property Caption: String read FCaption write SetCaption;
    property OnClick: TNotifyEvent read FOnClick write FOnClick;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    function HasParent: Boolean; override;
    function GetParentComponent: TComponent; override;
    procedure GetChildren(AProc: TGetChildProc; ARoot: TComponent); override;
    procedure SetBounds(ALeft, ATop, AWidth, AHeight: Integer); virtual;
    procedure Invalidate;
    procedure PaintTree(const ACanvas: ILMXCanvas);
    // O controle mais à frente no ponto. X e Y saem relativos a ele
    function ControlAt(var AX, AY: Single): TLMXControl;
    function ChildCount: Integer;
    function CanFocus: Boolean; virtual;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); virtual;
    procedure MouseMove(AX, AY: Single); virtual;
    procedure MouseUp(AX, AY: Single); virtual;
    procedure MouseLeave; virtual;
    // ASteps: para baixo é positivo. Falso: quem está em volta recebe
    function MouseWheel(ASteps: Integer): Boolean; virtual;
    function CursorAt(AX, AY: Single): TLMXCursor; virtual;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); virtual;
    procedure KeyText(const AText: UnicodeString); virtual;
    // Falso: o Tab passa para o próximo controle
    function KeyTab(ABack: Boolean): Boolean; virtual;
    // O foco vai para outro controle. Uma exceção aqui o segura neste
    procedure FocusLeft; virtual;
    property Parent: TLMXControl read FParent write SetParent;
    property Children[AIndex: Integer]: TLMXControl read GetChild;
  published
    property Left: Integer read FLeft write SetLeft default 0;
    property Top: Integer read FTop write SetTop default 0;
    property Width: Integer read FWidth write SetWidth;
    property Height: Integer read FHeight write SetHeight;
  end;

const
  // As cores de todos os controles
  LMXAccent = $FF2C6AA0;
  LMXTextColor = $FF303030;
  LMXLineColor = $FFC4C4C4;

function LMXTextFont: TLMXFont;
// A linha de base que centraliza o texto na altura
function LMXBaseline(const ACanvas: ILMXCanvas; AHeight: Integer): Single;

implementation

uses
  TypInfo;

function LMXTextFont: TLMXFont;
begin
  Result := LMXFont('Segoe UI', 12); // 9 pt, a do Windows
end;

function LMXBaseline(const ACanvas: ILMXCanvas; AHeight: Integer): Single;
var
  Ascent, Descent: Single;
begin
  ACanvas.FontHeight(LMXTextFont, Ascent, Descent);
  Result := (AHeight + Ascent - Descent) / 2;
end;

{ TLMXControl }

constructor TLMXControl.Create(AOwner: TComponent);
begin
  FChildren := TFPList.Create;
  inherited Create(AOwner);
end;

destructor TLMXControl.Destroy;
begin
  while FChildren.Count > 0 do
    Children[FChildren.Count - 1].Free;
  Parent := nil;
  inherited Destroy;
  FChildren.Free;
end;

procedure TLMXControl.DefineProperties(AFiler: TFiler);
begin
  // Nada: ver a declaração
end;

procedure TLMXControl.GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
begin
  ALeft := FLeft;
  ATop := FTop;
  AWidth := FWidth;
  AHeight := FHeight;
end;

procedure TLMXControl.SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  SetBounds(ALeft, ATop, AWidth, AHeight);
end;

function TLMXControl.DesignParent: TComponent;
begin
  Result := FParent;
end;

function TLMXControl.AcceptsDesignChildren: Boolean;
begin
  Result := False;
end;

function TLMXControl.AddDesignChild(AChild: TComponent): Boolean;
begin
  Result := AcceptsDesignChildren and (AChild is TLMXControl);
  if Result then
    TLMXControl(AChild).Parent := Self;
end;

procedure TLMXControl.DesignPaint(ABits: Pointer; AWidth, AHeight: Integer);
var
  Canvas: ILMXCanvas;
begin
  Canvas := LMXCreateSurface(ABits, AWidth, AHeight, AWidth * 4, 1);
  Canvas.Translate(FLeft, FTop);
  PaintTree(Canvas);
end;

function TLMXControl.HasParent: Boolean;
begin
  Result := FParent <> nil;
end;

function TLMXControl.GetParentComponent: TComponent;
begin
  Result := FParent;
end;

procedure TLMXControl.SetParentComponent(AParent: TComponent);
begin
  // No designer a raiz é um TForm: o controle fica sem pai, solto no formulário
  if AParent is TLMXControl then
    Parent := TLMXControl(AParent);
end;

procedure TLMXControl.GetChildren(AProc: TGetChildProc; ARoot: TComponent);
var
  I: Integer;
begin
  for I := 0 to ChildCount - 1 do
    if Children[I].Owner = ARoot then
      AProc(Children[I]);
end;

procedure TLMXControl.SetParent(AValue: TLMXControl);
begin
  if AValue = FParent then
    Exit;
  if FParent <> nil then
  begin
    FParent.Invalidate;
    FParent.FChildren.Remove(Self);
  end;
  FParent := AValue;
  if FParent <> nil then
    FParent.FChildren.Add(Self);
  Invalidate;
end;

function TLMXControl.GetChild(AIndex: Integer): TLMXControl;
begin
  Result := TLMXControl(FChildren[AIndex]);
end;

function TLMXControl.ChildCount: Integer;
begin
  Result := FChildren.Count;
end;

function TLMXControl.Host: ILMXHost;
begin
  if FParent = nil then
    Result := nil
  else
    Result := FParent.Host;
end;

procedure TLMXControl.Invalidate;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  if (Shown <> nil) and not (csDestroying in ComponentState) then
    Shown.Redraw;
end;

procedure TLMXControl.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  FLeft := ALeft;
  FTop := ATop;
  if AWidth > 0 then
    FWidth := AWidth;
  if AHeight > 0 then
    FHeight := AHeight;
  Invalidate;
end;

procedure TLMXControl.SetLeft(AValue: Integer);
begin
  SetBounds(AValue, FTop, FWidth, FHeight);
end;

procedure TLMXControl.SetTop(AValue: Integer);
begin
  SetBounds(FLeft, AValue, FWidth, FHeight);
end;

procedure TLMXControl.SetWidth(AValue: Integer);
begin
  SetBounds(FLeft, FTop, AValue, FHeight);
end;

procedure TLMXControl.SetHeight(AValue: Integer);
begin
  SetBounds(FLeft, FTop, FWidth, AValue);
end;

procedure TLMXControl.SetName(const AValue: TComponentName);
var
  Follows: Boolean;
begin
  Follows := not (csLoading in ComponentState) and (FCaption = Name)
    and IsPublishedProp(Self, 'Caption');
  inherited SetName(AValue);
  if Follows then
    Caption := AValue;
end;

procedure TLMXControl.SetCaption(const AValue: String);
begin
  FCaption := AValue;
  Invalidate;
end;

procedure TLMXControl.Paint(const ACanvas: ILMXCanvas);
begin
end;

procedure TLMXControl.PaintTree(const ACanvas: ILMXCanvas);
var
  I: Integer;
begin
  Paint(ACanvas);
  for I := 0 to ChildCount - 1 do
  begin
    ACanvas.Save;
    ACanvas.Translate(Children[I].Left, Children[I].Top);
    Children[I].PaintTree(ACanvas);
    ACanvas.Restore;
  end;
end;

function TLMXControl.ControlAt(var AX, AY: Single): TLMXControl;
var
  I: Integer;
begin
  for I := ChildCount - 1 downto 0 do
    with Children[I] do
      if (AX >= Left) and (AY >= Top) and (AX < Left + Width) and (AY < Top + Height) then
      begin
        AX := AX - Left;
        AY := AY - Top;
        Exit(ControlAt(AX, AY));
      end;
  Result := Self;
end;

function TLMXControl.CanFocus: Boolean;
begin
  Result := False;
end;

procedure TLMXControl.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
end;

procedure TLMXControl.MouseMove(AX, AY: Single);
begin
end;

procedure TLMXControl.MouseUp(AX, AY: Single);
begin
end;

procedure TLMXControl.MouseLeave;
begin
end;

function TLMXControl.MouseWheel(ASteps: Integer): Boolean;
begin
  Result := False;
end;

function TLMXControl.CursorAt(AX, AY: Single): TLMXCursor;
begin
  Result := lcArrow;
end;

procedure TLMXControl.KeyDown(AKey: TLMXKey; AExtend: Boolean);
begin
end;

procedure TLMXControl.KeyText(const AText: UnicodeString);
begin
end;

function TLMXControl.KeyTab(ABack: Boolean): Boolean;
begin
  Result := False;
end;

procedure TLMXControl.FocusLeft;
begin
end;

end.
