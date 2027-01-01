unit LmxControls;

{$mode objfpc}{$H+}

{
  Os controles do LMX. Não são janelas do Windows nem usam a LCL: formam uma árvore, e a raiz
  (TLmxForm, ou o designer) manda desenhar tudo em uma superfície só.
}

interface

uses
  Classes, SysUtils, LmxCanvas, LmxDesign;

type
  TLmxControl = class;

  { O que os controles pedem a quem os mostra. No designer não há ninguém }
  ILmxHost = interface
    ['{0C4B0B0B-5F0A-4C0E-8C55-1F1E6C9A7A02}']
    procedure Redraw;
    procedure Focus(AControl: TLmxControl);
    function Focused: TLmxControl;
    function CaretShown: Boolean;
    procedure CopyText(const AText: UnicodeString);
    function PasteText: UnicodeString;
    function Confirm(const AText: String): Boolean;
    // Medir texto fora do desenho, para achar a letra debaixo do mouse
    function Measure: ILmxCanvas;
  end;

  // lkFirst e lkLast: Ctrl+Home e Ctrl+End. lkDeleteRow: Ctrl+Delete
  TLmxKey = (lkLeft, lkRight, lkHome, lkEnd, lkBack, lkDelete, lkEnter, lkAll, lkCopy, lkCut,
    lkPaste, lkUp, lkDown, lkPageUp, lkPageDown, lkFirst, lkLast, lkInsert, lkDeleteRow, lkEscape,
    lkF2);

  TLmxCursor = (lcArrow, lcSizeWE);

  { TLmxControl }

  TLmxControl = class(TComponent, IPasCraftDesigned)
  private
    FParent: TLmxControl;
    FChildren: TFPList;
    FLeft, FTop, FWidth, FHeight: Integer;
    FCaption: String;
    FOnClick: TNotifyEvent;
    procedure SetParent(AValue: TLmxControl);
    procedure SetLeft(AValue: Integer);
    procedure SetTop(AValue: Integer);
    procedure SetWidth(AValue: Integer);
    procedure SetHeight(AValue: Integer);
    function GetChild(AIndex: Integer): TLmxControl;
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
    procedure Paint(const ACanvas: ILmxCanvas); virtual;
    function Host: ILmxHost; virtual;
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
    procedure PaintTree(const ACanvas: ILmxCanvas);
    // O controle mais à frente no ponto. X e Y saem relativos a ele
    function ControlAt(var AX, AY: Single): TLmxControl;
    function ChildCount: Integer;
    function CanFocus: Boolean; virtual;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); virtual;
    procedure MouseMove(AX, AY: Single); virtual;
    procedure MouseUp(AX, AY: Single); virtual;
    procedure MouseLeave; virtual;
    // ASteps: para baixo é positivo. Falso: quem está em volta recebe
    function MouseWheel(ASteps: Integer): Boolean; virtual;
    function CursorAt(AX, AY: Single): TLmxCursor; virtual;
    procedure KeyDown(AKey: TLmxKey; AExtend: Boolean); virtual;
    procedure KeyText(const AText: UnicodeString); virtual;
    // Falso: o Tab passa para o próximo controle
    function KeyTab(ABack: Boolean): Boolean; virtual;
    // O foco vai para outro controle. Uma exceção aqui o segura neste
    procedure FocusLeft; virtual;
    property Parent: TLmxControl read FParent write SetParent;
    property Children[AIndex: Integer]: TLmxControl read GetChild;
  published
    property Left: Integer read FLeft write SetLeft default 0;
    property Top: Integer read FTop write SetTop default 0;
    property Width: Integer read FWidth write SetWidth;
    property Height: Integer read FHeight write SetHeight;
  end;

  { TLmxPanel }

  TLmxPanel = class(TLmxControl)
  private
    FShadowBlur: Integer;
    procedure SetShadowBlur(AValue: Integer);
  protected
    function AcceptsDesignChildren: Boolean; override;
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
  published
    // 0: sem sombra. Ela sai para fora do painel
    property ShadowBlur: Integer read FShadowBlur write SetShadowBlur default 16;
  end;

  { TLmxLabel: só para o protótipo ter texto solto }

  TLmxLabel = class(TLmxControl)
  protected
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
  published
    property Caption;
  end;

  { TLmxButton }

  TLmxButton = class(TLmxControl)
  private
    FHover, FPressed: Boolean;
  protected
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    function CanFocus: Boolean; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure MouseLeave; override;
    procedure KeyDown(AKey: TLmxKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
  published
    property Caption;
    property OnClick;
  end;

  { TLmxEdit }

  TLmxEdit = class(TLmxControl)
  private
    FText: UnicodeString;
    FCaret, FAnchor: Integer; // letras antes do cursor e da outra ponta da seleção
    FScroll: Single;
    FSelecting: Boolean;
    FMaxLength: Integer;
    FOnChange: TNotifyEvent;
    function GetText: String;
    procedure SetText(const AValue: String);
    function Next(AIndex, AStep: Integer): Integer;
    function WidthTo(const ACanvas: ILmxCanvas; AIndex: Integer): Single;
    function IndexAt(AX: Single): Integer;
    procedure MoveTo(AIndex: Integer; AExtend: Boolean);
    procedure Replace(const AText: UnicodeString);
    function GetSelected: UnicodeString;
  protected
    FRadius: Single;
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    function CanFocus: Boolean; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure KeyDown(AKey: TLmxKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    property Selected: UnicodeString read GetSelected;
    property Caret: Integer read FCaret;
    // Quantas letras se pode digitar. Zero: sem limite
    property MaxLength: Integer read FMaxLength write FMaxLength;
  published
    property Text: String read GetText write SetText;
    property OnChange: TNotifyEvent read FOnChange write FOnChange;
  end;

implementation

uses
  TypInfo;

const
  Accent = $FF2C6AA0;
  AccentHover = $FF3B7DB6;
  AccentPressed = $FF225A8A;
  TextColor = $FF303030;
  LineColor = $FFC4C4C4;
  Padding = 8;

function TextFont: TLmxFont;
begin
  Result := LmxFont('Segoe UI', 12); // 9 pt, a do Windows
end;

{ A linha de base que centraliza o texto na altura }
function Baseline(const ACanvas: ILmxCanvas; AHeight: Integer): Single;
var
  Ascent, Descent: Single;
begin
  ACanvas.FontHeight(TextFont, Ascent, Descent);
  Result := (AHeight + Ascent - Descent) / 2;
end;

{ TLmxControl }

constructor TLmxControl.Create(AOwner: TComponent);
begin
  FChildren := TFPList.Create;
  inherited Create(AOwner);
end;

destructor TLmxControl.Destroy;
begin
  while FChildren.Count > 0 do
    Children[FChildren.Count - 1].Free;
  Parent := nil;
  inherited Destroy;
  FChildren.Free;
end;

procedure TLmxControl.DefineProperties(AFiler: TFiler);
begin
  // Nada: ver a declaração
end;

procedure TLmxControl.GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
begin
  ALeft := FLeft;
  ATop := FTop;
  AWidth := FWidth;
  AHeight := FHeight;
end;

procedure TLmxControl.SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  SetBounds(ALeft, ATop, AWidth, AHeight);
end;

function TLmxControl.DesignParent: TComponent;
begin
  Result := FParent;
end;

function TLmxControl.AcceptsDesignChildren: Boolean;
begin
  Result := False;
end;

function TLmxControl.AddDesignChild(AChild: TComponent): Boolean;
begin
  Result := AcceptsDesignChildren and (AChild is TLmxControl);
  if Result then
    TLmxControl(AChild).Parent := Self;
end;

procedure TLmxControl.DesignPaint(ABits: Pointer; AWidth, AHeight: Integer);
var
  Canvas: ILmxCanvas;
begin
  Canvas := LmxCreateSurface(ABits, AWidth, AHeight, AWidth * 4, 1);
  Canvas.Translate(FLeft, FTop);
  PaintTree(Canvas);
end;

function TLmxControl.HasParent: Boolean;
begin
  Result := FParent <> nil;
end;

function TLmxControl.GetParentComponent: TComponent;
begin
  Result := FParent;
end;

procedure TLmxControl.SetParentComponent(AParent: TComponent);
begin
  // No designer a raiz é um TForm: o controle fica sem pai, solto no formulário
  if AParent is TLmxControl then
    Parent := TLmxControl(AParent);
end;

procedure TLmxControl.GetChildren(AProc: TGetChildProc; ARoot: TComponent);
var
  I: Integer;
begin
  for I := 0 to ChildCount - 1 do
    if Children[I].Owner = ARoot then
      AProc(Children[I]);
end;

procedure TLmxControl.SetParent(AValue: TLmxControl);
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

function TLmxControl.GetChild(AIndex: Integer): TLmxControl;
begin
  Result := TLmxControl(FChildren[AIndex]);
end;

function TLmxControl.ChildCount: Integer;
begin
  Result := FChildren.Count;
end;

function TLmxControl.Host: ILmxHost;
begin
  if FParent = nil then
    Result := nil
  else
    Result := FParent.Host;
end;

procedure TLmxControl.Invalidate;
var
  Shown: ILmxHost;
begin
  Shown := Host;
  if (Shown <> nil) and not (csDestroying in ComponentState) then
    Shown.Redraw;
end;

procedure TLmxControl.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  FLeft := ALeft;
  FTop := ATop;
  if AWidth > 0 then
    FWidth := AWidth;
  if AHeight > 0 then
    FHeight := AHeight;
  Invalidate;
end;

procedure TLmxControl.SetLeft(AValue: Integer);
begin
  SetBounds(AValue, FTop, FWidth, FHeight);
end;

procedure TLmxControl.SetTop(AValue: Integer);
begin
  SetBounds(FLeft, AValue, FWidth, FHeight);
end;

procedure TLmxControl.SetWidth(AValue: Integer);
begin
  SetBounds(FLeft, FTop, AValue, FHeight);
end;

procedure TLmxControl.SetHeight(AValue: Integer);
begin
  SetBounds(FLeft, FTop, FWidth, AValue);
end;

procedure TLmxControl.SetName(const AValue: TComponentName);
var
  Follows: Boolean;
begin
  Follows := not (csLoading in ComponentState) and (FCaption = Name)
    and IsPublishedProp(Self, 'Caption');
  inherited SetName(AValue);
  if Follows then
    Caption := AValue;
end;

procedure TLmxControl.SetCaption(const AValue: String);
begin
  FCaption := AValue;
  Invalidate;
end;

procedure TLmxControl.Paint(const ACanvas: ILmxCanvas);
begin
end;

procedure TLmxControl.PaintTree(const ACanvas: ILmxCanvas);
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

function TLmxControl.ControlAt(var AX, AY: Single): TLmxControl;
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

function TLmxControl.CanFocus: Boolean;
begin
  Result := False;
end;

procedure TLmxControl.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
end;

procedure TLmxControl.MouseMove(AX, AY: Single);
begin
end;

procedure TLmxControl.MouseUp(AX, AY: Single);
begin
end;

procedure TLmxControl.MouseLeave;
begin
end;

function TLmxControl.MouseWheel(ASteps: Integer): Boolean;
begin
  Result := False;
end;

function TLmxControl.CursorAt(AX, AY: Single): TLmxCursor;
begin
  Result := lcArrow;
end;

procedure TLmxControl.KeyDown(AKey: TLmxKey; AExtend: Boolean);
begin
end;

procedure TLmxControl.KeyText(const AText: UnicodeString);
begin
end;

function TLmxControl.KeyTab(ABack: Boolean): Boolean;
begin
  Result := False;
end;

procedure TLmxControl.FocusLeft;
begin
end;

{ TLmxPanel }

constructor TLmxPanel.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  SetBounds(0, 0, 200, 120);
  FShadowBlur := 16;
end;

function TLmxPanel.AcceptsDesignChildren: Boolean;
begin
  Result := True;
end;

procedure TLmxPanel.SetShadowBlur(AValue: Integer);
begin
  FShadowBlur := AValue;
  Invalidate;
end;

procedure TLmxPanel.Paint(const ACanvas: ILmxCanvas);
var
  Shape: TLmxRect;
begin
  Shape := LmxRect(0, 0, Width, Height);
  if FShadowBlur > 0 then
    ACanvas.Shadow(LmxOffset(Shape, 0, FShadowBlur / 4), 8, FShadowBlur, $50000000);
  ACanvas.FillRound(Shape, 8, $FFFFFFFF);
  ACanvas.StrokeRound(Shape, 8, 1, $FFDCDCDC);
end;

{ TLmxLabel }

constructor TLmxLabel.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  SetBounds(0, 0, 160, 20);
end;

procedure TLmxLabel.Paint(const ACanvas: ILmxCanvas);
begin
  ACanvas.DrawText(Caption, 0, Baseline(ACanvas, Height), TextFont, TextColor);
end;

{ TLmxButton }

constructor TLmxButton.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  SetBounds(0, 0, 96, 32);
end;

function TLmxButton.CanFocus: Boolean;
begin
  Result := True;
end;

procedure TLmxButton.Paint(const ACanvas: ILmxCanvas);
var
  Shape: TLmxRect;
  Color: TLmxColor;
begin
  Shape := LmxRect(0, 0, Width, Height);
  Color := Accent;
  if FPressed and FHover then
    Color := AccentPressed
  else if FHover then
    Color := AccentHover;
  ACanvas.FillRound(Shape, 6, Color);
  if (Host <> nil) and (Host.Focused = Self) then
    ACanvas.StrokeRound(LmxInflate(Shape, -2, -2), 4, 1, $FFFFFFFF);
  ACanvas.DrawText(Caption, (Width - ACanvas.TextWidth(Caption, TextFont)) / 2,
    Baseline(ACanvas, Height), TextFont, $FFFFFFFF);
end;

procedure TLmxButton.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
  FPressed := True;
  Invalidate;
end;

procedure TLmxButton.MouseMove(AX, AY: Single);
var
  Inside: Boolean;
begin
  Inside := (AX >= 0) and (AY >= 0) and (AX < Width) and (AY < Height);
  if Inside = FHover then
    Exit;
  FHover := Inside;
  Invalidate;
end;

procedure TLmxButton.MouseUp(AX, AY: Single);
var
  Click: Boolean;
begin
  MouseMove(AX, AY);
  Click := FPressed and FHover;
  FPressed := False;
  Invalidate;
  if Click and Assigned(FOnClick) then
    FOnClick(Self);
end;

procedure TLmxButton.MouseLeave;
begin
  FHover := False;
  Invalidate;
end;

procedure TLmxButton.KeyDown(AKey: TLmxKey; AExtend: Boolean);
begin
  if (AKey = lkEnter) and Assigned(FOnClick) then
    FOnClick(Self);
end;

procedure TLmxButton.KeyText(const AText: UnicodeString);
begin
  if (AText = ' ') and Assigned(FOnClick) then
    FOnClick(Self);
end;

{ TLmxEdit }

constructor TLmxEdit.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FRadius := 6;
  SetBounds(0, 0, 200, 32);
end;

function TLmxEdit.CanFocus: Boolean;
begin
  Result := True;
end;

function TLmxEdit.GetText: String;
begin
  Result := UTF8Encode(FText);
end;

procedure TLmxEdit.SetText(const AValue: String);
begin
  FText := UTF8Decode(AValue);
  FCaret := Length(FText);
  FAnchor := FCaret;
  Invalidate;
end;

function TLmxEdit.GetSelected: UnicodeString;
begin
  if FAnchor < FCaret then
    Result := Copy(FText, FAnchor + 1, FCaret - FAnchor)
  else
    Result := Copy(FText, FCaret + 1, FAnchor - FCaret);
end;

{ A posição ao lado. Pula de uma vez os símbolos de duas partes }
function TLmxEdit.Next(AIndex, AStep: Integer): Integer;
begin
  Result := AIndex + AStep;
  if (Result > 0) and (Result < Length(FText)) and (Ord(FText[Result + 1]) >= $DC00)
    and (Ord(FText[Result + 1]) <= $DFFF) then
    Inc(Result, AStep);
  if Result < 0 then
    Result := 0;
  if Result > Length(FText) then
    Result := Length(FText);
end;

function TLmxEdit.WidthTo(const ACanvas: ILmxCanvas; AIndex: Integer): Single;
begin
  Result := ACanvas.TextWidth(UTF8Encode(Copy(FText, 1, AIndex)), TextFont);
end;

function TLmxEdit.IndexAt(AX: Single): Integer;
var
  Canvas: ILmxCanvas;
  Before, After: Single;
  Following: Integer;
begin
  Result := 0;
  if Host = nil then
    Exit;
  Canvas := Host.Measure;
  AX := AX - Padding + FScroll;
  Before := 0;
  while Result < Length(FText) do
  begin
    Following := Next(Result, 1);
    After := WidthTo(Canvas, Following);
    if AX < (Before + After) / 2 then
      Exit;
    Before := After;
    Result := Following;
  end;
end;

procedure TLmxEdit.MoveTo(AIndex: Integer; AExtend: Boolean);
begin
  FCaret := AIndex;
  if not AExtend then
    FAnchor := AIndex;
  Invalidate;
end;

procedure TLmxEdit.Replace(const AText: UnicodeString);
var
  First, Room: Integer;
  Added: UnicodeString;
begin
  First := FCaret;
  if FAnchor < First then
    First := FAnchor;
  Delete(FText, First + 1, Abs(FCaret - FAnchor));
  Added := AText;
  Room := FMaxLength - Length(FText);
  if (FMaxLength > 0) and (Length(Added) > Room) then
  begin
    if Room < 0 then
      Room := 0;
    // Um símbolo de duas partes não entra pela metade
    if (Room > 0) and (Ord(Added[Room]) >= $D800) and (Ord(Added[Room]) <= $DBFF) then
      Dec(Room);
    SetLength(Added, Room);
  end;
  Insert(Added, FText, First + 1);
  MoveTo(First + Length(Added), False);
  if Assigned(FOnChange) then
    FOnChange(Self);
end;

procedure TLmxEdit.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
  FSelecting := True;
  MoveTo(IndexAt(AX), AExtend);
end;

procedure TLmxEdit.MouseMove(AX, AY: Single);
begin
  if FSelecting then
    MoveTo(IndexAt(AX), True);
end;

procedure TLmxEdit.MouseUp(AX, AY: Single);
begin
  FSelecting := False;
end;

procedure TLmxEdit.KeyDown(AKey: TLmxKey; AExtend: Boolean);
var
  Pasted: UnicodeString;
  I: Integer;
begin
  case AKey of
    lkLeft: MoveTo(Next(FCaret, -1), AExtend);
    lkRight: MoveTo(Next(FCaret, 1), AExtend);
    lkHome, lkFirst: MoveTo(0, AExtend);
    lkEnd, lkLast: MoveTo(Length(FText), AExtend);
    lkBack, lkDelete, lkDeleteRow:
    begin
      if FCaret = FAnchor then
        if AKey = lkBack then
          FCaret := Next(FCaret, -1)
        else
          FCaret := Next(FCaret, 1);
      if FCaret <> FAnchor then
        Replace('');
    end;
    lkAll:
    begin
      FAnchor := 0;
      MoveTo(Length(FText), True);
    end;
    lkCopy, lkCut:
      if (FCaret <> FAnchor) and (Host <> nil) then
      begin
        Host.CopyText(Selected);
        if AKey = lkCut then
          Replace('');
      end;
    lkPaste:
      if Host <> nil then
      begin
        Pasted := Host.PasteText;
        // Uma linha só
        for I := 1 to Length(Pasted) do
          if Ord(Pasted[I]) < 32 then
            Pasted[I] := ' ';
        if Pasted <> '' then
          Replace(Pasted);
      end;
  end;
end;

procedure TLmxEdit.KeyText(const AText: UnicodeString);
begin
  Replace(AText);
end;

procedure TLmxEdit.Paint(const ACanvas: ILmxCanvas);
var
  Shape: TLmxRect;
  Focused: Boolean;
  Position, Other, Swap, Visible, Base, Ascent, Descent: Single;
begin
  Focused := (Host <> nil) and (Host.Focused = Self);
  Shape := LmxRect(0, 0, Width, Height);
  ACanvas.FillRound(Shape, FRadius, $FFFFFFFF);
  if Focused then
    ACanvas.StrokeRound(Shape, FRadius, 2, Accent)
  else
    ACanvas.StrokeRound(Shape, FRadius, 1, LineColor);

  Position := WidthTo(ACanvas, FCaret);
  Visible := Width - 2 * Padding;
  if Position - FScroll > Visible - 1 then
    FScroll := Position - Visible + 1;
  if Position < FScroll then
    FScroll := Position;
  Base := Baseline(ACanvas, Height);
  ACanvas.FontHeight(TextFont, Ascent, Descent);
  ACanvas.Save;
  ACanvas.ClipRect(LmxRect(Padding - 1, 0, Width - Padding + 1, Height));
  ACanvas.Translate(Padding - FScroll, 0);
  if Focused and (FCaret <> FAnchor) then
  begin
    Other := WidthTo(ACanvas, FAnchor);
    Swap := Position;
    if Other < Swap then
    begin
      Swap := Other;
      Other := Position;
    end;
    ACanvas.FillRound(LmxRect(Swap, Base - Ascent, Other, Base + Descent), 0, $FFB7D6EF);
  end;
  ACanvas.DrawText(Text, 0, Base, TextFont, TextColor);
  if Focused and Host.CaretShown then
    ACanvas.FillRound(LmxRect(Position, Base - Ascent, Position + 1, Base + Descent), 0,
      TextColor);
  ACanvas.Restore;
end;

end.
