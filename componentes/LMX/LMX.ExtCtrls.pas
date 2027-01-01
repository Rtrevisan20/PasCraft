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
    FShadowBlur: Integer;
    procedure SetShadowBlur(AValue: Integer);
  protected
    function AcceptsDesignChildren: Boolean; override;
    function CoversParent: Boolean; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
  published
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

{ TLMXPanel }

constructor TLMXPanel.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  SetBounds(0, 0, 200, 120);
  FShadowBlur := 16;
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
var
  Shape: TLMXRect;
begin
  Shape := LMXRect(0, 0, Width, Height);
  // Sem fundo, a sombra apareceria por dentro
  if (FShadowBlur > 0) and (Color <> clNone) then
    ACanvas.Shadow(LMXOffset(Shape, 0, FShadowBlur / 4), 8, FShadowBlur, $50000000);
  ACanvas.FillRound(Shape, 8, LMXColor(Color, $FFFFFFFF));
  ACanvas.StrokeRound(Shape, 8, 1, $FFDCDCDC);
end;

initialization
  RegisterClass(TLMXPanel);

end.
