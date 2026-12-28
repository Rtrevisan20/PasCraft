unit PasCraftUIPaint;

{$mode objfpc}{$H+}

{
  View: desenha um retângulo com cantos, degradê, borda e sombra.

  Cada ponto é calculado pela distância até a borda da forma. É isso que deixa os cantos
  lisos, sem depender de nenhuma biblioteca além da LCL.
}

interface

uses
  Classes, Graphics, GraphType, IntfGraphics, PasCraftUIStyle;

{ Desenha por cima do que já está em ABitmap. AShape: o retângulo, sem a sombra }
procedure PaintShape(ABitmap: TBitmap; const AShape: TRect; ARadius: Single;
  const ALook: TPcPaintLook; ADirection: TPcDirection; AShadow: TPcShadow);

implementation

uses
  Math;

type
  TChannels = array[0..2] of Single; // vermelho, verde e azul

function ChannelsOf(AColor: TColor): TChannels;
begin
  AColor := ColorToRGB(AColor);
  Result[0] := Red(AColor);
  Result[1] := Green(AColor);
  Result[2] := Blue(AColor);
end;

{ Negativa dentro da forma. X e Y a partir do centro }
function Distance(X, Y, AHalfWidth, AHalfHeight, ARadius: Single): Single; inline;
begin
  X := Abs(X) - AHalfWidth + ARadius;
  Y := Abs(Y) - AHalfHeight + ARadius;
  if (X > 0) and (Y > 0) then
    Result := Sqrt(X * X + Y * Y) - ARadius
  else
    Result := Max(X, Y) - ARadius;
end;

procedure PaintShape(ABitmap: TBitmap; const AShape: TRect; ARadius: Single;
  const ALook: TPcPaintLook; ADirection: TPcDirection; AShadow: TPcShadow);
var
  Image: TLazIntfImage;
  Positions: array[0..2] of Integer;
  Fill, FillTo, Border, Shade, Row, Paint: TChannels;
  HalfW, HalfH, CenterX, CenterY, X, Y, D, Alpha, Inner, Soft, ShadeAlpha: Single;
  Blur: Single;
  Line, Pixel: PByte;
  I, PixelX, PixelY, Step, PlainFrom, PlainTo: Integer;

  procedure Blend(const AColor: TChannels; AAlpha: Single);
  var
    J: Integer;
  begin
    for J := 0 to 2 do
      Pixel[Positions[J]] :=
        Round(Pixel[Positions[J]] + (AColor[J] - Pixel[Positions[J]]) * AAlpha);
  end;

  procedure Mix(const A, B: TChannels; AAmount: Single; out AResult: TChannels);
  var
    J: Integer;
  begin
    AAmount := EnsureRange(AAmount, 0, 1);
    for J := 0 to 2 do
      AResult[J] := A[J] + (B[J] - A[J]) * AAmount;
  end;

begin
  if (AShape.Right <= AShape.Left) or (AShape.Bottom <= AShape.Top) then
    Exit;
  Image := ABitmap.CreateIntfImage;
  try
    Step := Image.DataDescription.BitsPerPixel div 8;
    if (Step < 3) or (Image.DataDescription.RedPrec <> 8) then
      Exit; // uma tela de poucas cores: fica só o fundo
    Positions[0] := Image.DataDescription.RedShift div 8;
    Positions[1] := Image.DataDescription.GreenShift div 8;
    Positions[2] := Image.DataDescription.BlueShift div 8;
    if Image.DataDescription.ByteOrder = riboMSBFirst then
      for I := 0 to 2 do
        Positions[I] := Step - 1 - Positions[I];

    Fill := ChannelsOf(ALook.Color);
    FillTo := ChannelsOf(ALook.ColorTo);
    Border := ChannelsOf(ALook.BorderColor);
    Shade := ChannelsOf(AShadow.Color);
    Blur := Max(AShadow.Blur, 0.5);
    HalfW := (AShape.Right - AShape.Left) / 2;
    HalfH := (AShape.Bottom - AShape.Top) / 2;
    CenterX := AShape.Left + HalfW;
    CenterY := AShape.Top + HalfH;
    ARadius := EnsureRange(ARadius, 0, Min(HalfW, HalfH));

    // Entre estas colunas não há canto nem borda dos lados
    I := Ceil(Max(ARadius, ALook.BorderWidth)) + 1;
    PlainFrom := AShape.Left + I;
    PlainTo := AShape.Right - I;

    for PixelY := 0 to Image.Height - 1 do
    begin
      Line := Image.GetDataLineStart(PixelY);
      Y := PixelY + 0.5 - CenterY;
      if ADirection = pdVertical then
        Mix(Fill, FillTo, (Y + HalfH) / (2 * HalfH), Row);
      for PixelX := 0 to Image.Width - 1 do
      begin
        Pixel := Line + PixelX * Step;
        X := PixelX + 0.5 - CenterX;
        if (PixelX >= PlainFrom) and (PixelX < PlainTo) then
          D := Abs(Y) - HalfH
        else
          D := Distance(X, Y, HalfW, HalfH, ARadius);
        Alpha := EnsureRange(0.5 - D, 0, 1);
        // A sombra só aparece fora da forma, ou através de uma forma transparente
        if (AShadow.Opacity > 0) and (Alpha * ALook.Opacity < 1) then
        begin
          Soft := Distance(X - AShadow.OffsetX, Y - AShadow.OffsetY, HalfW, HalfH, ARadius);
          Soft := EnsureRange((Blur - Soft) / (2 * Blur), 0, 1);
          ShadeAlpha := Soft * Soft * (3 - 2 * Soft) * AShadow.Opacity / 255 * (1 - Alpha);
          if ShadeAlpha > 0 then
            Blend(Shade, ShadeAlpha);
        end;
        if Alpha = 0 then
          Continue;
        if ADirection = pdHorizontal then
          Mix(Fill, FillTo, (X + HalfW) / (2 * HalfW), Row);
        Inner := EnsureRange(0.5 - D - ALook.BorderWidth, 0, 1);
        if Inner = 1 then
          Blend(Row, Alpha * ALook.Opacity)
        else
        begin
          Mix(Border, Row, Inner, Paint);
          Blend(Paint, Alpha * ALook.Opacity);
        end;
      end;
    end;
    ABitmap.LoadFromIntfImage(Image);
  finally
    Image.Free;
  end;
end;

end.
