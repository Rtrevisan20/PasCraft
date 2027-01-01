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

  /// <summary>Encosta o controle em um lado do pai. Os de cima e de baixo ficam com a largura toda, e o
  /// alClient, com o que sobrar.</summary>
  TLMXAlign = (alNone, alTop, alBottom, alLeft, alRight, alClient);

  /// <summary>Os lados do pai que o controle acompanha quando ele muda de tamanho.</summary>
  TLMXAnchorKind = (akTop, akLeft, akRight, akBottom);
  TLMXAnchors = set of TLMXAnchorKind;

  { TLMXSpacing }

  /// <summary>Um espaço em cada lado, em pixels.</summary>
  TLMXSpacing = class(TPersistent)
  private
    FLeft, FTop, FRight, FBottom, FAround: Integer;
    FOnChange: TNotifyEvent;
    procedure SetSide(AIndex, AValue: Integer);
    function GetSide(AIndex: Integer): Integer;
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
    // ARect sem este espaço
    function Inside(const ARect: TRect): TRect;
  published
    property Left: Integer index 0 read GetSide write SetSide default 0;
    property Top: Integer index 1 read GetSide write SetSide default 0;
    property Right: Integer index 2 read GetSide write SetSide default 0;
    property Bottom: Integer index 3 read GetSide write SetSide default 0;
    /// <summary>Somado aos quatro lados.</summary>
    property Around: Integer index 4 read GetSide write SetSide default 0;
  end;

  { TLMXConstraints }

  /// <summary>O menor e o maior tamanho. 0: sem limite.</summary>
  TLMXConstraints = class(TPersistent)
  private
    FMinWidth, FMinHeight, FMaxWidth, FMaxHeight: Integer;
    FOnChange: TNotifyEvent;
    procedure SetLimit(AIndex, AValue: Integer);
    function GetLimit(AIndex: Integer): Integer;
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
    procedure Apply(var AWidth, AHeight: Integer);
  published
    property MinWidth: Integer index 0 read GetLimit write SetLimit default 0;
    property MinHeight: Integer index 1 read GetLimit write SetLimit default 0;
    property MaxWidth: Integer index 2 read GetLimit write SetLimit default 0;
    property MaxHeight: Integer index 3 read GetLimit write SetLimit default 0;
  end;

  { TLMXControl }

  TLMXControl = class(TComponent, IPasCraftDesigned)
  private
    FParent: TLMXControl;
    FChildren: TFPList;
    FLeft, FTop, FWidth, FHeight: Integer;
    FCaption: String;
    FOnClick: TNotifyEvent;
    FAlign: TLMXAlign;
    FAnchors: TLMXAnchors;
    FMargins, FPadding: TLMXSpacing;
    FConstraints: TLMXConstraints;
    // De onde os Anchors contam: o lugar que o programa escolheu e o tamanho do pai naquela hora, -1
    // enquanto não se sabe. Contar sempre daqui não acumula erro
    FBase: TRect;
    FBaseWidth, FBaseHeight: Integer;
    // O último tamanho escolhido, para quando o controle deixar o Align
    FFreeWidth, FFreeHeight: Integer;
    FPlacing: Boolean;
    procedure SetAlign(AValue: TLMXAlign);
    procedure SetAnchors(AValue: TLMXAnchors);
    procedure SetMargins(AValue: TLMXSpacing);
    procedure SetPadding(AValue: TLMXSpacing);
    procedure SetConstraints(AValue: TLMXConstraints);
    procedure MarginsChanged(ASender: TObject);
    procedure PaddingChanged(ASender: TObject);
    procedure ConstraintsChanged(ASender: TObject);
    procedure ArrangeParent;
    procedure NeedBase(AWidth, AHeight: Integer);
    procedure Place(ALeft, ATop, AWidth, AHeight: Integer);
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
    procedure LeaveDesignParent;
    procedure DesignArrange(AWidth, AHeight: Integer);
    procedure DesignPaint(ABits: Pointer; AWidth, AHeight: Integer);
  protected
    function AcceptsDesignChildren: Boolean; virtual;
    // Como na LCL, um texto igual ao nome acompanha o nome: é assim que um botão novo nasce
    procedure SetName(const AValue: TComponentName); override;
    procedure SetCaption(const AValue: String); virtual;
    procedure SetParentComponent(AParent: TComponent); override;
    // O TComponent guarda a posição do ícone como Left e Top; aqui eles são de verdade
    procedure DefineProperties(AFiler: TFiler); override;
    procedure Loaded; override;
    // Põe os filhos nos lugares que o Align e os Anchors deles pedem
    procedure Arrange;
    procedure Paint(const ACanvas: ILMXCanvas); virtual;
    function Host: ILMXHost; virtual;
    property Caption: String read FCaption write SetCaption;
    property OnClick: TNotifyEvent read FOnClick write FOnClick;
    property Align: TLMXAlign read FAlign write SetAlign default alNone;
    property Anchors: TLMXAnchors read FAnchors write SetAnchors default [akTop, akLeft];
    property Margins: TLMXSpacing read FMargins write SetMargins;
    property Padding: TLMXSpacing read FPadding write SetPadding;
    property Constraints: TLMXConstraints read FConstraints write SetConstraints;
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

  { TLMXVisualControl }

  /// <summary>Um controle que fica dentro do formulário: mostra as propriedades que todos eles
  /// têm.</summary>
  TLMXVisualControl = class(TLMXControl)
  published
    /// <summary>Encosta em um lado do pai, ou o ocupa todo.</summary>
    property Align;
    /// <summary>Os lados do pai que o controle acompanha. Só vale com Align em alNone.</summary>
    property Anchors;
    /// <summary>O espaço em volta do controle, usado com o Align.</summary>
    property Margins;
    /// <summary>O menor e o maior tamanho do controle.</summary>
    property Constraints;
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
  Math, TypInfo;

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

{ TLMXSpacing }

constructor TLMXSpacing.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FOnChange := AOnChange;
end;

procedure TLMXSpacing.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXSpacing) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FLeft := TLMXSpacing(ASource).FLeft;
  FTop := TLMXSpacing(ASource).FTop;
  FRight := TLMXSpacing(ASource).FRight;
  FBottom := TLMXSpacing(ASource).FBottom;
  FAround := TLMXSpacing(ASource).FAround;
  FOnChange(Self);
end;

function TLMXSpacing.GetSide(AIndex: Integer): Integer;
begin
  case AIndex of
    0: Result := FLeft;
    1: Result := FTop;
    2: Result := FRight;
    3: Result := FBottom;
  else
    Result := FAround;
  end;
end;

procedure TLMXSpacing.SetSide(AIndex, AValue: Integer);
begin
  if AValue = GetSide(AIndex) then
    Exit;
  case AIndex of
    0: FLeft := AValue;
    1: FTop := AValue;
    2: FRight := AValue;
    3: FBottom := AValue;
  else
    FAround := AValue;
  end;
  FOnChange(Self);
end;

function TLMXSpacing.Inside(const ARect: TRect): TRect;
begin
  Result.Left := ARect.Left + FLeft + FAround;
  Result.Top := ARect.Top + FTop + FAround;
  Result.Right := ARect.Right - FRight - FAround;
  Result.Bottom := ARect.Bottom - FBottom - FAround;
end;

{ TLMXConstraints }

constructor TLMXConstraints.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FOnChange := AOnChange;
end;

procedure TLMXConstraints.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXConstraints) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FMinWidth := TLMXConstraints(ASource).FMinWidth;
  FMinHeight := TLMXConstraints(ASource).FMinHeight;
  FMaxWidth := TLMXConstraints(ASource).FMaxWidth;
  FMaxHeight := TLMXConstraints(ASource).FMaxHeight;
  FOnChange(Self);
end;

function TLMXConstraints.GetLimit(AIndex: Integer): Integer;
begin
  case AIndex of
    0: Result := FMinWidth;
    1: Result := FMinHeight;
    2: Result := FMaxWidth;
  else
    Result := FMaxHeight;
  end;
end;

procedure TLMXConstraints.SetLimit(AIndex, AValue: Integer);
begin
  AValue := Max(AValue, 0);
  if AValue = GetLimit(AIndex) then
    Exit;
  case AIndex of
    0: FMinWidth := AValue;
    1: FMinHeight := AValue;
    2: FMaxWidth := AValue;
  else
    FMaxHeight := AValue;
  end;
  FOnChange(Self);
end;

{ O mínimo vale mais do que o máximo }
procedure TLMXConstraints.Apply(var AWidth, AHeight: Integer);
begin
  if FMaxWidth > 0 then
    AWidth := Min(AWidth, FMaxWidth);
  if FMaxHeight > 0 then
    AHeight := Min(AHeight, FMaxHeight);
  AWidth := Max(AWidth, FMinWidth);
  AHeight := Max(AHeight, FMinHeight);
end;

{ Põe cada controle de AControls no lugar dentro de um pai deste tamanho. APadding pode ser nil. A ordem
  é a da LCL: em cima, embaixo, à esquerda, à direita e, com o que sobrar, o alClient }
procedure ArrangeControls(AControls: TFPList; AWidth, AHeight: Integer; APadding: TLMXSpacing);
var
  Space: TRect;

  // Do lado para dentro: assim, arrastar um controle muda a ordem
  function Before(A, B: TLMXControl): Boolean;
  begin
    case A.FAlign of
      alTop: Result := A.FTop < B.FTop;
      alBottom: Result := A.FTop + A.FHeight > B.FTop + B.FHeight;
      alLeft: Result := A.FLeft < B.FLeft;
      alRight: Result := A.FLeft + A.FWidth > B.FLeft + B.FWidth;
    else
      Result := False;
    end;
  end;

  procedure Put(AControl: TLMXControl);
  var
    Room: TRect;
    W, H: Integer;
  begin
    Room := AControl.FMargins.Inside(Space);
    W := Max(Room.Right - Room.Left, 1);
    H := Max(Room.Bottom - Room.Top, 1);
    if AControl.FAlign in [alLeft, alRight] then
      W := AControl.FWidth;
    if AControl.FAlign in [alTop, alBottom] then
      H := AControl.FHeight;
    AControl.FConstraints.Apply(W, H);
    if AControl.FAlign = alRight then
      Room.Left := Room.Right - W;
    if AControl.FAlign = alBottom then
      Room.Top := Room.Bottom - H;
    AControl.Place(Room.Left, Room.Top, W, H);
    // O que sobra começa depois do controle e da margem dele
    case AControl.FAlign of
      alTop: Inc(Space.Top, Room.Top - Space.Top + H + AControl.FMargins.Bottom + AControl.FMargins.Around);
      alBottom: Space.Bottom := Room.Top - AControl.FMargins.Top - AControl.FMargins.Around;
      alLeft: Inc(Space.Left, Room.Left - Space.Left + W + AControl.FMargins.Right + AControl.FMargins.Around);
      alRight: Space.Right := Room.Left - AControl.FMargins.Left - AControl.FMargins.Around;
    end;
  end;

  procedure Anchor(AControl: TLMXControl);
  var
    Right, Down: Integer;
    R: TRect;
  begin
    Right := AWidth - AControl.FBaseWidth;
    Down := AHeight - AControl.FBaseHeight;
    R := AControl.FBase;
    // Sem nenhum dos dois lados, o controle anda a metade e mantém o lugar em relação ao meio
    if [akLeft, akRight] * AControl.FAnchors = [] then
      Right := Right div 2;
    if [akTop, akBottom] * AControl.FAnchors = [] then
      Down := Down div 2;
    if not (akLeft in AControl.FAnchors) then
      Inc(R.Left, Right);
    if (akRight in AControl.FAnchors) or not (akLeft in AControl.FAnchors) then
      Inc(R.Right, Right);
    if not (akTop in AControl.FAnchors) then
      Inc(R.Top, Down);
    if (akBottom in AControl.FAnchors) or not (akTop in AControl.FAnchors) then
      Inc(R.Bottom, Down);
    AControl.Place(R.Left, R.Top, Max(R.Right - R.Left, 1), Max(R.Bottom - R.Top, 1));
  end;

var
  Side: TLMXAlign;
  Sorted: TFPList;
  Control: TLMXControl;
  I, J: Integer;
begin
  for I := 0 to AControls.Count - 1 do
    TLMXControl(AControls[I]).NeedBase(AWidth, AHeight);
  Space := Rect(0, 0, AWidth, AHeight);
  if APadding <> nil then
    Space := APadding.Inside(Space);
  Sorted := TFPList.Create;
  try
    for Side := alTop to alClient do
    begin
      Sorted.Clear;
      for I := 0 to AControls.Count - 1 do
      begin
        Control := TLMXControl(AControls[I]);
        if Control.FAlign <> Side then
          Continue;
        J := Sorted.Count;
        while (J > 0) and Before(Control, TLMXControl(Sorted[J - 1])) do
          Dec(J);
        Sorted.Insert(J, Control);
      end;
      for I := 0 to Sorted.Count - 1 do
        Put(TLMXControl(Sorted[I]));
    end;
  finally
    Sorted.Free;
  end;
  for I := 0 to AControls.Count - 1 do
    if TLMXControl(AControls[I]).FAlign = alNone then
      Anchor(TLMXControl(AControls[I]));
end;

{ TLMXControl }

constructor TLMXControl.Create(AOwner: TComponent);
begin
  FChildren := TFPList.Create;
  FAnchors := [akTop, akLeft];
  FMargins := TLMXSpacing.Create(@MarginsChanged);
  FPadding := TLMXSpacing.Create(@PaddingChanged);
  FConstraints := TLMXConstraints.Create(@ConstraintsChanged);
  FBaseWidth := -1;
  inherited Create(AOwner);
end;

destructor TLMXControl.Destroy;
begin
  while FChildren.Count > 0 do
    Children[FChildren.Count - 1].Free;
  Parent := nil;
  inherited Destroy;
  FChildren.Free;
  FMargins.Free;
  FPadding.Free;
  FConstraints.Free;
end;

procedure TLMXControl.Loaded;
begin
  inherited Loaded;
  Arrange;
end;

procedure TLMXControl.SetAlign(AValue: TLMXAlign);
var
  Old: TLMXAlign;
  W, H: Integer;
begin
  if AValue = FAlign then
    Exit;
  Old := FAlign;
  FAlign := AValue;
  if csLoading in ComponentState then
    Exit;
  // O tamanho de antes do Align, e não o que ele esticou
  W := FFreeWidth;
  H := FFreeHeight;
  if ((Old in [alTop, alBottom]) and (AValue in [alLeft, alRight]) and (W = FWidth))
    or ((Old in [alLeft, alRight]) and (AValue in [alTop, alBottom]) and (H = FHeight)) then
  begin
    // Veio esticado do .lfm: a altura da faixa passa a ser a largura
    W := FHeight;
    H := FWidth;
  end;
  FBaseWidth := -1;
  Place(FLeft, FTop, W, H);
  ArrangeParent;
end;

procedure TLMXControl.SetAnchors(AValue: TLMXAnchors);
begin
  if AValue = FAnchors then
    Exit;
  FAnchors := AValue;
  // Contam do lugar em que o controle está agora
  FBaseWidth := -1;
  ArrangeParent;
end;

procedure TLMXControl.SetMargins(AValue: TLMXSpacing);
begin
  FMargins.Assign(AValue);
end;

procedure TLMXControl.SetPadding(AValue: TLMXSpacing);
begin
  FPadding.Assign(AValue);
end;

procedure TLMXControl.SetConstraints(AValue: TLMXConstraints);
begin
  FConstraints.Assign(AValue);
end;

procedure TLMXControl.MarginsChanged(ASender: TObject);
begin
  if FAlign <> alNone then
    ArrangeParent;
end;

procedure TLMXControl.PaddingChanged(ASender: TObject);
begin
  Arrange;
end;

procedure TLMXControl.ConstraintsChanged(ASender: TObject);
begin
  if not (csLoading in ComponentState) then
    SetBounds(FLeft, FTop, FWidth, FHeight);
end;

procedure TLMXControl.ArrangeParent;
begin
  // No designer, quem está solto no formulário é arranjado pelo DesignArrange
  if FParent <> nil then
    FParent.Arrange;
end;

procedure TLMXControl.Arrange;
begin
  if (FChildren.Count > 0) and (ComponentState * [csLoading, csDestroying] = []) then
    ArrangeControls(FChildren, FWidth, FHeight, FPadding);
end;

{ O lugar de onde os Anchors contam. Vai até os filhos antes de qualquer um mudar de tamanho: os
  lugares do .lfm valem para o tamanho que o pai tem nele }
procedure TLMXControl.NeedBase(AWidth, AHeight: Integer);
var
  I: Integer;
begin
  if FBaseWidth < 0 then
  begin
    FBase := Bounds(FLeft, FTop, FWidth, FHeight);
    FBaseWidth := AWidth;
    FBaseHeight := AHeight;
  end;
  for I := 0 to ChildCount - 1 do
    Children[I].NeedBase(FWidth, FHeight);
end;

{ Muda o lugar sem que ele passe a ser o escolhido pelo programa }
procedure TLMXControl.Place(ALeft, ATop, AWidth, AHeight: Integer);
begin
  if (ALeft = FLeft) and (ATop = FTop) and (AWidth = FWidth) and (AHeight = FHeight) then
    Exit;
  FPlacing := True;
  try
    SetBounds(ALeft, ATop, AWidth, AHeight);
  finally
    FPlacing := False;
  end;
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

procedure TLMXControl.LeaveDesignParent;
begin
  Parent := nil;
end;

{ Os que estão soltos no formulário do designer não têm pai: são os outros do mesmo dono }
procedure TLMXControl.DesignArrange(AWidth, AHeight: Integer);
var
  Roots: TFPList;
  I: Integer;
begin
  Roots := TFPList.Create;
  try
    for I := 0 to Owner.ComponentCount - 1 do
      if (Owner.Components[I] is TLMXControl) and (TLMXControl(Owner.Components[I]).FParent = nil) then
        Roots.Add(Owner.Components[I]);
    ArrangeControls(Roots, AWidth, AHeight, nil);
  finally
    Roots.Free;
  end;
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
var
  Old: TLMXControl;
begin
  if AValue = FParent then
    Exit;
  Old := FParent;
  if Old <> nil then
  begin
    Old.Invalidate;
    Old.FChildren.Remove(Self);
  end;
  FParent := AValue;
  FBaseWidth := -1;
  if FParent <> nil then
    FParent.FChildren.Add(Self);
  if FAlign <> alNone then
  begin
    if Old <> nil then
      Old.Arrange;
    ArrangeParent;
  end;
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
var
  Resized, Chosen: Boolean;
begin
  if AWidth <= 0 then
    AWidth := FWidth;
  if AHeight <= 0 then
    AHeight := FHeight;
  if not (csLoading in ComponentState) then
    FConstraints.Apply(AWidth, AHeight);
  Resized := (AWidth <> FWidth) or (AHeight <> FHeight);
  Chosen := not FPlacing;
  if Chosen then
  begin
    // O tamanho que não mudou pode ser o do Align
    if AWidth <> FWidth then
      FFreeWidth := AWidth;
    if AHeight <> FHeight then
      FFreeHeight := AHeight;
    FBaseWidth := -1;
  end;
  FLeft := ALeft;
  FTop := ATop;
  FWidth := AWidth;
  FHeight := AHeight;
  if Chosen and (FParent <> nil) and (FParent.ComponentState * [csLoading, csDestroying] = []) then
    if FAlign <> alNone then
      FParent.Arrange
    else
      NeedBase(FParent.Width, FParent.Height);
  if Resized then
    Arrange;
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
