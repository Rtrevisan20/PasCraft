program LMXBench;

{$mode objfpc}{$H+}
{$apptype console}

{
  Mede o desenho de um painel de 1920x1080 com sombra: LMX (Skia) e o protótipo da LCL.
  Uso: LMXBench [arquivo.png]. O PNG mostra o painel do LMX, para conferir que saiu certo.
}

uses
  Interfaces, Windows, SysUtils, Classes, Graphics, FPImage, FPWritePNG,
  PasCraftUIStyle, PasCraftUIPaint, LMX.Canvas, LMX.Skia.Canvas;

const
  W = 1920;
  H = 1080;
  Rounds = 100;

type
  TTimes = array[0..Rounds - 1] of Double;

var
  Frequency: Int64;
  Info: Windows.TBitmapInfo;
  Bits: Pointer;
  Screen, Window: HDC;
  Target: HWND;
  Dib: HBITMAP;

function Now_: Double;
var
  Count: Int64;
begin
  QueryPerformanceCounter(Count);
  Result := Count * 1000 / Frequency;
end;

procedure Report(const AName: String; ATimes: TTimes);
var
  I, J: Integer;
  T: Double;
begin
  for I := 1 to Rounds - 1 do
    for J := I downto 1 do
      if ATimes[J] < ATimes[J - 1] then
      begin
        T := ATimes[J];
        ATimes[J] := ATimes[J - 1];
        ATimes[J - 1] := T;
      end;
  WriteLn(Format('%-34s mediana %7.2f ms   mínimo %7.2f   p95 %7.2f',
    [AName, ATimes[Rounds div 2], ATimes[0], ATimes[Rounds * 95 div 100]]));
end;

procedure DrawPanel(const ACanvas: ILMXCanvas);
var
  Shape: TLMXRect;
begin
  // As mesmas medidas do painel da LCL: raio 8, sombra 12, deslocada 4 para baixo
  Shape := LMXRect(12, 8, W - 12, H - 16);
  ACanvas.Clear($FFF0F0F0);
  ACanvas.Shadow(LMXOffset(Shape, 0, 4), 8, 12, $60000000);
  ACanvas.FillRound(Shape, 8, $FFFFFFFF);
  ACanvas.StrokeRound(Shape, 8, 1, $FFD0D0D0);
end;

procedure SavePng(const AFile: String);
var
  Image: TFPMemoryImage;
  Writer: TFPWriterPNG;
  X, Y: Integer;
  P: PByte;
begin
  Image := TFPMemoryImage.Create(W, H);
  Writer := TFPWriterPNG.Create;
  try
    P := Bits;
    for Y := 0 to H - 1 do
      for X := 0 to W - 1 do
      begin
        Image.Colors[X, Y] := FPColor(P[2] * 257, P[1] * 257, P[0] * 257);
        Inc(P, 4);
      end;
    Image.SaveToFile(AFile, Writer);
  finally
    Writer.Free;
    Image.Free;
  end;
end;

procedure MeasureLMX;
var
  Canvas: ILMXCanvas;
  Draw, Total: TTimes;
  I: Integer;
  Start: Double;
begin
  Start := Now_;
  Canvas := LMXCreateSurface(Bits, W, H, W * 4, 1);
  DrawPanel(Canvas);
  WriteLn(Format('LMX, primeiro desenho com a DLL: %.2f ms', [Now_ - Start]));
  for I := 0 to Rounds - 1 do
  begin
    Start := Now_;
    // Uma superfície por desenho, como na janela
    Canvas := LMXCreateSurface(Bits, W, H, W * 4, 1);
    DrawPanel(Canvas);
    Draw[I] := Now_ - Start;
    SetDIBitsToDevice(Window, 0, 0, W, H, 0, 0, 0, H, Bits, Info, DIB_RGB_COLORS);
    GdiFlush;
    Total[I] := Now_ - Start;
  end;
  Report('LMX, só o desenho', Draw);
  Report('LMX, desenho e cópia para a tela', Total);
end;

procedure MeasureLcl;
var
  Bitmap: Graphics.TBitmap;
  Shadow: TPcShadow;
  Look: TPcPaintLook;
  Draw, Total: TTimes;
  I: Integer;
  Start: Double;
begin
  Bitmap := Graphics.TBitmap.Create;
  Shadow := TPcShadow.Create(nil);
  try
    Shadow.Blur := 12;
    Shadow.OffsetY := 4;
    Shadow.Opacity := 96;
    Look := Default(TPcPaintLook);
    Look.Color := clWhite;
    Look.ColorTo := clWhite;
    Look.BorderColor := $00D0D0D0;
    Look.BorderWidth := 1;
    Look.Opacity := 1;
    Bitmap.PixelFormat := pf32bit;
    Bitmap.SetSize(W, H);
    for I := 0 to Rounds - 1 do
    begin
      Start := Now_;
      Bitmap.Canvas.Brush.Color := $00F0F0F0;
      Bitmap.Canvas.FillRect(0, 0, W, H);
      PaintShape(Bitmap, Rect(12, 8, W - 12, H - 16), 8, Look, pdVertical, Shadow);
      Draw[I] := Now_ - Start;
      BitBlt(Window, 0, 0, W, H, Bitmap.Canvas.Handle, 0, 0, SRCCOPY);
      GdiFlush;
      Total[I] := Now_ - Start;
    end;
  finally
    Shadow.Free;
    Bitmap.Free;
  end;
  Report('LCL, só o desenho', Draw);
  Report('LCL, desenho e cópia para a tela', Total);
end;

begin
  QueryPerformanceFrequency(Frequency);
  Info := Default(Windows.TBitmapInfo);
  Info.bmiHeader.biSize := SizeOf(Info.bmiHeader);
  Info.bmiHeader.biWidth := W;
  Info.bmiHeader.biHeight := -H;
  Info.bmiHeader.biPlanes := 1;
  Info.bmiHeader.biBitCount := 32;
  Screen := GetDC(0);
  Dib := CreateDIBSection(Screen, Info, DIB_RGB_COLORS, Bits, 0, 0);
  // Uma janela visível: a cópia para uma escondida não custa nada
  Target := CreateWindowEx(WS_EX_NOACTIVATE or WS_EX_TOOLWINDOW, 'STATIC', '',
    WS_POPUP or WS_VISIBLE, 0, 0, W, H, 0, 0, HInstance, nil);
  Window := GetDC(Target);
  MeasureLMX;
  if ParamCount > 0 then
    SavePng(ParamStr(1));
  MeasureLcl;
  ReleaseDC(Target, Window);
  DestroyWindow(Target);
  DeleteObject(Dib);
  ReleaseDC(0, Screen);
end.
