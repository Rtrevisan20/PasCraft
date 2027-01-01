unit LMX.ExtCtrls;

{$mode objfpc}{$H+}

{ Os controles da ExtCtrls da LCL: por enquanto, o painel }

interface

uses
  Classes, LMX.Canvas, LMX.Graphics, LMX.Controls;

type
  { TLMXPanel }

  TLMXPanel = class(TLMXVisualControl)
  private
    FShadowBlur, FCornerRadius: Integer;
    FBorder: TLMXBorderLine;
    FAlignment: TAlignment;
    FVerticalAlignment: TVerticalAlignment;
    FWordWrap: Boolean;
    procedure SetShadowBlur(AValue: Integer);
    procedure SetCornerRadius(AValue: Integer);
    procedure SetBorder(AValue: TLMXBorderLine);
    procedure SetAlignment(AValue: TAlignment);
    procedure SetVerticalAlignment(AValue: TVerticalAlignment);
    procedure SetWordWrap(AValue: Boolean);
    procedure BorderChanged(ASender: TObject);
  protected
    // Um painel nasce sem texto
    procedure SetName(const AValue: TComponentName); override;
    function AcceptsDesignChildren: Boolean; override;
    function CoversParent: Boolean; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
  published
    /// <summary>O texto do painel, atrás dos controles de dentro. Nasce vazio.</summary>
    property Caption;
    property Alignment: TAlignment read FAlignment write SetAlignment default taCenter;
    property VerticalAlignment: TVerticalAlignment read FVerticalAlignment write SetVerticalAlignment
      default taVerticalCenter;
    /// <summary>Quebra em mais linhas o texto que não couber na largura.</summary>
    property WordWrap: Boolean read FWordWrap write SetWordWrap default False;
    /// <summary>A linha em volta do painel.</summary>
    property Border: TLMXBorderLine read FBorder write SetBorder;
    /// <summary>O arredondado dos cantos, em pixels. 0 deixa os cantos retos.</summary>
    property CornerRadius: Integer read FCornerRadius write SetCornerRadius default 8;
    /// <summary>O espaço entre a borda e os controles de dentro que usam o Align.</summary>
    property Padding;
    /// <summary>A vez do painel com o Tab, que passa pelos controles de dentro.</summary>
    property TabOrder;
    property OnDblClick;
    /// <summary>O teclado entrou em um controle de dentro.</summary>
    property OnEnter;
    /// <summary>O teclado saiu dos controles de dentro.</summary>
    property OnExit;
    // 0: sem sombra. Ela sai para fora do painel
    property ShadowBlur: Integer read FShadowBlur write SetShadowBlur default 16;
  end;

implementation

uses
  Math;

{ TLMXPanel }

constructor TLMXPanel.Create(AOwner: TComponent);
begin
  FBorder := TLMXBorderLine.Create(Self, @BorderChanged, 1);
  FCornerRadius := 8;
  FAlignment := taCenter;
  FVerticalAlignment := taVerticalCenter;
  inherited Create(AOwner);
  SetBounds(0, 0, 200, 120);
  FShadowBlur := 16;
end;

destructor TLMXPanel.Destroy;
begin
  inherited Destroy;
  FBorder.Free;
end;

procedure TLMXPanel.SetName(const AValue: TComponentName);
var
  Old: String;
begin
  Old := Caption;
  inherited SetName(AValue);
  Caption := Old;
end;

procedure TLMXPanel.BorderChanged(ASender: TObject);
begin
  Invalidate;
end;

procedure TLMXPanel.SetBorder(AValue: TLMXBorderLine);
begin
  FBorder.Assign(AValue);
end;

procedure TLMXPanel.SetCornerRadius(AValue: Integer);
begin
  FCornerRadius := Max(AValue, 0);
  Invalidate;
end;

procedure TLMXPanel.SetAlignment(AValue: TAlignment);
begin
  FAlignment := AValue;
  Invalidate;
end;

procedure TLMXPanel.SetVerticalAlignment(AValue: TVerticalAlignment);
begin
  FVerticalAlignment := AValue;
  Invalidate;
end;

procedure TLMXPanel.SetWordWrap(AValue: Boolean);
begin
  FWordWrap := AValue;
  Invalidate;
end;

function TLMXPanel.AcceptsDesignChildren: Boolean;
begin
  Result := True;
end;

procedure TLMXPanel.SetShadowBlur(AValue: Integer);
begin
  FShadowBlur := AValue;
  Invalidate;
end;

function TLMXPanel.CoversParent: Boolean;
begin
  Result := Color <> clNone;
end;

procedure TLMXPanel.Paint(const ACanvas: ILMXCanvas);
const
  Layouts: array[TVerticalAlignment] of TTextLayout = (tlTop, tlBottom, tlCenter);
var
  Shape: TLMXRect;
  Room: TRect;
begin
  Shape := LMXRect(0, 0, Width, Height);
  // Sem fundo, a sombra apareceria por dentro
  if (FShadowBlur > 0) and (Color <> clNone) then
    ACanvas.Shadow(LMXOffset(Shape, 0, FShadowBlur / 4), CornerRadius, FShadowBlur, $50000000);
  ACanvas.FillRound(Shape, CornerRadius, LMXColor(Color, $FFFFFFFF));
  Border.Paint(ACanvas, Shape, CornerRadius, $FFDCDCDC);
  Room := Padding.Inside(Rect(0, 0, Width, Height));
  PaintText(ACanvas, LMXRect(Room.Left, Room.Top, Room.Right, Room.Bottom), Caption, FAlignment,
    Layouts[FVerticalAlignment], FWordWrap, FontColor(LMXTextColor));
end;

initialization
  RegisterClass(TLMXPanel);

end.
