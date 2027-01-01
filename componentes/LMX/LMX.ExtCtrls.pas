unit LMX.ExtCtrls;

{$mode objfpc}{$H+}

{ Os controles da ExtCtrls da LCL: por enquanto, o painel }

interface

uses
  Classes, LMX.Canvas, LMX.Controls;

type
  { TLMXPanel }

  TLMXPanel = class(TLMXControl)
  private
    FShadowBlur: Integer;
    procedure SetShadowBlur(AValue: Integer);
  protected
    function AcceptsDesignChildren: Boolean; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
  published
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

procedure TLMXPanel.Paint(const ACanvas: ILMXCanvas);
var
  Shape: TLMXRect;
begin
  Shape := LMXRect(0, 0, Width, Height);
  if FShadowBlur > 0 then
    ACanvas.Shadow(LMXOffset(Shape, 0, FShadowBlur / 4), 8, FShadowBlur, $50000000);
  ACanvas.FillRound(Shape, 8, $FFFFFFFF);
  ACanvas.StrokeRound(Shape, 8, 1, $FFDCDCDC);
end;

initialization
  RegisterClass(TLMXPanel);

end.
