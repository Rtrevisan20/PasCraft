unit LMX.Skia.Canvas;

{$mode objfpc}{$H+}

{ A interface de desenho do LMX feita com o Skia, pelo processador }

interface

uses
  LMX.Canvas;

function CreateSkiaSurface(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single): ILMXCanvas;

implementation

uses
  SysUtils, Math, LMX.Skia.Api;

const
  // O Skia conta com infinito e NaN; o Free Pascal levantaria um erro. Fica desligado só
  // durante cada chamada, para as contas do programa continuarem avisando
  AllMasked = [exInvalidOp, exDenormalized, exZeroDivide, exOverflow, exUnderflow,
    exPrecision];

type
  TSkiaCanvas = class(TInterfacedObject, ILMXCanvas)
  private
    FSurface, FCanvas, FPaint, FRound: TSkHandle;
    FScale: Single;
    procedure SetPaint(AColor: TLMXColor; AStyle: LongInt; AWidth: Single);
    procedure DrawRound(const ARect: TLMXRect; ARadius: Single);
  public
    constructor Create(ABits: Pointer; AWidth, AHeight, AStride: Integer; AScale: Single);
    destructor Destroy; override;
    procedure Clear(AColor: TLMXColor);
    procedure Save;
    procedure SaveOpacity(AOpacity: Single);
    procedure Restore;
    procedure Translate(AX, AY: Single);
    procedure ClipRect(const ARect: TLMXRect);
    procedure FillRound(const ARect: TLMXRect; ARadius: Single; AColor: TLMXColor);
    procedure StrokeRound(const ARect: TLMXRect; ARadius, AWidth: Single; AColor: TLMXColor);
    procedure Shadow(const ARect: TLMXRect; ARadius, ABlur: Single; AColor: TLMXColor);
    procedure DrawText(const AText: String; AX, AY: Single; const AFont: TLMXFontData;
      AColor: TLMXColor);
    function TextWidth(const AText: String; const AFont: TLMXFontData): Single;
    procedure FontHeight(const AFont: TLMXFontData; out AAscent, ADescent: Single);
  end;

  TCachedFont = record
    Font: TLMXFontData;
    Handle: TSkHandle;
    // As fontes que já emprestaram uma letra a esta
    Spares: array of TSkHandle;
    // As letras que nenhuma fonte do Windows tem
    Unknown: array of Cardinal;
  end;

var
  Manager: TSkHandle = nil;
  // Vivem até o programa fechar: são poucas
  Fonts: array of TCachedFont;

const
  Weights: array[Boolean] of LongInt = (400, 700);
  Slants: array[Boolean] of LongInt = (0, 1);

function NewFont(ATypeface: TSkHandle; ASize: Single): TSkHandle;
begin
  Result := sk_font_new_with_values(ATypeface, ASize, 1, 0);
  sk_font_set_edging(Result, SK_EDGING_SUBPIXEL);
  sk_font_set_hinting(Result, SK_HINTING_SLIGHT);
  sk_font_set_subpixel(Result, True);
end;

{ A posição em Fonts }
function FontIndex(const AFont: TLMXFontData): Integer;
var
  I: Integer;
  Style, Typeface: TSkHandle;
begin
  for I := 0 to High(Fonts) do
    if (Fonts[I].Font.Size = AFont.Size) and (Fonts[I].Font.Bold = AFont.Bold)
      and (Fonts[I].Font.Italic = AFont.Italic) and (Fonts[I].Font.Name = AFont.Name) then
      Exit(I);
  if Manager = nil then
    Manager := sk_fontmgr_create_default();
  Style := sk_fontstyle_new(Weights[AFont.Bold], 5, Slants[AFont.Italic]);
  Typeface := sk_fontmgr_match_family_style(Manager, PChar(AFont.Name), Style);
  if Typeface = nil then
    Typeface := sk_fontmgr_match_family_style(Manager, 'Segoe UI', Style);
  sk_fontstyle_delete(Style);
  if Typeface = nil then
    raise Exception.CreateFmt('Não achei a fonte %s.', [AFont.Name]);
  Result := Length(Fonts);
  SetLength(Fonts, Result + 1);
  Fonts[Result].Font := AFont;
  Fonts[Result].Handle := NewFont(Typeface, AFont.Size);
  // A fonte guarda a sua própria referência
  sk_typeface_unref(Typeface);
end;

{ A fonte que tem a letra: a pedida, ou outra do Windows }
function FontFor(AIndex: Integer; ACharacter: Cardinal): TSkHandle;
var
  I: Integer;
  Style, Typeface: TSkHandle;
begin
  Result := Fonts[AIndex].Handle;
  if (ACharacter < 128) or (sk_font_unichar_to_glyph(Result, ACharacter) <> 0) then
    Exit;
  for I := 0 to High(Fonts[AIndex].Spares) do
    if sk_font_unichar_to_glyph(Fonts[AIndex].Spares[I], ACharacter) <> 0 then
      Exit(Fonts[AIndex].Spares[I]);
  for I := 0 to High(Fonts[AIndex].Unknown) do
    if Fonts[AIndex].Unknown[I] = ACharacter then
      Exit;
  Style := sk_fontstyle_new(Weights[Fonts[AIndex].Font.Bold], 5,
    Slants[Fonts[AIndex].Font.Italic]);
  Typeface := sk_fontmgr_match_family_style_character(Manager, PChar(Fonts[AIndex].Font.Name),
    Style, nil, 0, ACharacter);
  sk_fontstyle_delete(Style);
  if Typeface <> nil then
  begin
    Result := NewFont(Typeface, Fonts[AIndex].Font.Size);
    sk_typeface_unref(Typeface);
    Insert(Result, Fonts[AIndex].Spares, Length(Fonts[AIndex].Spares));
    if sk_font_unichar_to_glyph(Result, ACharacter) <> 0 then
      Exit;
    Result := Fonts[AIndex].Handle;
  end;
  Insert(ACharacter, Fonts[AIndex].Unknown, Length(Fonts[AIndex].Unknown));
end;

{ A parte do texto, a partir de AStart, que sai com uma fonte só. ALength em bytes }
function NextRun(AIndex: Integer; const AText: String; AStart: Integer;
  out ALength: Integer): TSkHandle;
var
  I, Start: Integer;
  Character: Cardinal;
  Font: TSkHandle;
begin
  Result := nil;
  I := AStart;
  while I <= Length(AText) do
  begin
    Start := I;
    Character := LMXNextChar(AText, I);
    case Character of
      // Estes não têm desenho: mudam a letra ao lado, e ficam com a fonte dela
      $200D, $FE00..$FE0F: Font := Result;
    else
      Font := FontFor(AIndex, Character);
    end;
    if Result = nil then
      Result := Font
    else if Font <> Result then
    begin
      ALength := Start - AStart;
      Exit;
    end;
  end;
  if Result = nil then
    Result := Fonts[AIndex].Handle;
  ALength := Length(AText) - AStart + 1;
end;

constructor TSkiaCanvas.Create(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single);
var
  Info: TSkImageInfo;
  Props: TSkHandle;
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    inherited Create;
    Info := Default(TSkImageInfo);
    Info.Width := AWidth;
    Info.Height := AHeight;
    Info.ColorType := SK_BGRA_8888;
    // Sempre há fundo: é o que permite o ClearType
    Info.AlphaType := SK_ALPHA_OPAQUE;
    Props := sk_surfaceprops_new(0, SK_GEOMETRY_RGB_H);
    FSurface := sk_surface_new_raster_direct(@Info, ABits, AStride, nil, nil, Props);
    sk_surfaceprops_delete(Props);
    if FSurface = nil then
      raise Exception.Create('O Skia não criou a superfície de desenho.');
    FCanvas := sk_surface_get_canvas(FSurface);
    FPaint := sk_paint_new();
    sk_paint_set_antialias(FPaint, True);
    FRound := sk_rrect_new();
    FScale := AScale;
    sk_canvas_scale(FCanvas, AScale, AScale);
  finally
    SetExceptionMask(Mask);
  end;
end;

destructor TSkiaCanvas.Destroy;
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    if FRound <> nil then
      sk_rrect_delete(FRound);
    if FPaint <> nil then
      sk_paint_delete(FPaint);
    if FSurface <> nil then
      sk_surface_unref(FSurface);
    inherited Destroy;
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.SetPaint(AColor: TLMXColor; AStyle: LongInt; AWidth: Single);
begin
  sk_paint_set_color(FPaint, AColor);
  sk_paint_set_style(FPaint, AStyle);
  sk_paint_set_stroke_width(FPaint, AWidth);
end;

procedure TSkiaCanvas.DrawRound(const ARect: TLMXRect; ARadius: Single);
begin
  sk_rrect_set_rect_xy(FRound, @ARect, ARadius, ARadius);
  sk_canvas_draw_rrect(FCanvas, FRound, FPaint);
end;

procedure TSkiaCanvas.Clear(AColor: TLMXColor);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    sk_canvas_clear(FCanvas, AColor);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.Save;
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    sk_canvas_save(FCanvas);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.SaveOpacity(AOpacity: Single);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    SetPaint(TLMXColor(Round(EnsureRange(AOpacity, 0, 1) * 255)) shl 24, SK_STYLE_FILL, 0);
    sk_canvas_save_layer(FCanvas, nil, FPaint);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.Restore;
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    sk_canvas_restore(FCanvas);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.Translate(AX, AY: Single);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    sk_canvas_translate(FCanvas, AX, AY);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.ClipRect(const ARect: TLMXRect);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    sk_canvas_clip_rect_with_operation(FCanvas, @ARect, SK_CLIP_INTERSECT, True);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.FillRound(const ARect: TLMXRect; ARadius: Single; AColor: TLMXColor);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    SetPaint(AColor, SK_STYLE_FILL, 0);
    DrawRound(ARect, ARadius);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.StrokeRound(const ARect: TLMXRect; ARadius, AWidth: Single;
  AColor: TLMXColor);
var
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    SetPaint(AColor, SK_STYLE_STROKE, AWidth);
    // A borda fica toda dentro de ARect
    DrawRound(LMXInflate(ARect, -AWidth / 2, -AWidth / 2), ARadius - AWidth / 2);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.Shadow(const ARect: TLMXRect; ARadius, ABlur: Single;
  AColor: TLMXColor);
var
  Filter: TSkHandle;
  Mask: TFPUExceptionMask;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    SetPaint(AColor, SK_STYLE_FILL, 0);
    Filter := sk_maskfilter_new_blur(SK_BLUR_NORMAL, ABlur / 2);
    sk_paint_set_maskfilter(FPaint, Filter);
    DrawRound(ARect, ARadius);
    sk_paint_set_maskfilter(FPaint, nil);
    if Filter <> nil then
      sk_maskfilter_unref(Filter);
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.DrawText(const AText: String; AX, AY: Single; const AFont: TLMXFontData;
  AColor: TLMXColor);
var
  Mask: TFPUExceptionMask;
  Index, Start, Count: Integer;
  Font: TSkHandle;
  First: Single;
  Metrics: TSkFontMetrics;

  // ADown: a partir da linha de base
  procedure Line(ADown, AThickness: Single);
  var
    Rect: TLMXRect;
  begin
    // Há fontes que não dizem a grossura
    AThickness := Max(Round(AThickness * FScale), 1) / FScale;
    // Em pontos inteiros da tela, para não sair borrada
    ADown := Round((AY + ADown) * FScale) / FScale;
    Rect := LMXRect(First, ADown, AX, ADown + AThickness);
    sk_canvas_draw_rect(FCanvas, @Rect, FPaint);
  end;

begin
  Mask := SetExceptionMask(AllMasked);
  try
    if AText = '' then
      Exit;
    First := AX;
    SetPaint(AColor, SK_STYLE_FILL, 0);
    Index := FontIndex(AFont);
    Start := 1;
    while Start <= Length(AText) do
    begin
      Font := NextRun(Index, AText, Start, Count);
      sk_canvas_draw_simple_text(FCanvas, @AText[Start], Count, SK_TEXT_UTF8, AX, AY, Font, FPaint);
      Inc(Start, Count);
      if (Start <= Length(AText)) or AFont.Underline or AFont.StrikeOut then
        AX := AX + sk_font_measure_text(Font, @AText[Start - Count], Count, SK_TEXT_UTF8, nil, nil);
    end;
    if AFont.Underline or AFont.StrikeOut then
    begin
      Metrics := Default(TSkFontMetrics);
      sk_font_get_metrics(Fonts[Index].Handle, @Metrics);
      if AFont.Underline then
        Line(Metrics.UnderlinePosition, Metrics.UnderlineThickness);
      if AFont.StrikeOut then
        Line(Metrics.StrikeoutPosition, Metrics.StrikeoutThickness);
    end;
  finally
    SetExceptionMask(Mask);
  end;
end;

function TSkiaCanvas.TextWidth(const AText: String; const AFont: TLMXFontData): Single;
var
  Mask: TFPUExceptionMask;
  Index, Start, Count: Integer;
  Font: TSkHandle;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    Result := 0;
    if AText = '' then
      Exit;
    Index := FontIndex(AFont);
    Start := 1;
    while Start <= Length(AText) do
    begin
      Font := NextRun(Index, AText, Start, Count);
      Result := Result + sk_font_measure_text(Font, @AText[Start], Count, SK_TEXT_UTF8, nil, nil);
      Inc(Start, Count);
    end;
  finally
    SetExceptionMask(Mask);
  end;
end;

procedure TSkiaCanvas.FontHeight(const AFont: TLMXFontData; out AAscent, ADescent: Single);
var
  Metrics: TSkFontMetrics;
  Mask: TFPUExceptionMask;
  Index: Integer;
begin
  Mask := SetExceptionMask(AllMasked);
  try
    Metrics := Default(TSkFontMetrics);
    // À parte: FontIndex pode mudar Fonts de lugar
    Index := FontIndex(AFont);
    sk_font_get_metrics(Fonts[Index].Handle, @Metrics);
    AAscent := -Metrics.Ascent;
    ADescent := Metrics.Descent;
  finally
    SetExceptionMask(Mask);
  end;
end;

function CreateSkiaSurface(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single): ILMXCanvas;
begin
  NeedSkia;
  Result := TSkiaCanvas.Create(ABits, AWidth, AHeight, AStride, AScale);
end;

initialization
  LMXCreateSurface := @CreateSkiaSurface;
end.
