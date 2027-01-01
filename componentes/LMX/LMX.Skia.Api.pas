unit LMX.Skia.Api;

{$mode objfpc}{$H+}

{
  Ligação com a libSkiaSharp.dll 4.159.0: só as funções que o LMX usa, escritas a partir dos
  cabeçalhos públicos de github.com/dotnet/skia (include/c, licença BSD de 3 cláusulas).

  A DLL é carregada na hora, para o designer da IDE abrir mesmo sem ela.
}

interface

const
  SkiaLibrary = 'libSkiaSharp.dll';

  SK_BGRA_8888 = 6;
  SK_ALPHA_OPAQUE = 1;
  SK_GEOMETRY_RGB_H = 1;
  SK_STYLE_FILL = 0;
  SK_STYLE_STROKE = 1;
  SK_CLIP_INTERSECT = 1;
  SK_BLUR_NORMAL = 0;
  SK_TEXT_UTF8 = 0;
  SK_EDGING_SUBPIXEL = 2;
  SK_HINTING_SLIGHT = 1;

type
  TSkHandle = Pointer;

  TSkRect = record
    Left, Top, Right, Bottom: Single;
  end;
  PSkRect = ^TSkRect;

  TSkImageInfo = record
    ColorSpace: TSkHandle;
    Width, Height, ColorType, AlphaType: LongInt;
  end;
  PSkImageInfo = ^TSkImageInfo;

  TSkFontMetrics = record
    Flags: LongWord;
    Top, Ascent, Descent, Bottom, Leading, AvgCharWidth, MaxCharWidth, XMin, XMax, XHeight,
    CapHeight, UnderlineThickness, UnderlinePosition, StrikeoutThickness,
    StrikeoutPosition: Single;
  end;
  PSkFontMetrics = ^TSkFontMetrics;

var
  sk_surface_new_raster_direct: function(AInfo: PSkImageInfo; APixels: Pointer; ARow: SizeUInt;
    ARelease, AContext: Pointer; AProps: TSkHandle): TSkHandle; cdecl;
  sk_surface_unref: procedure(ASurface: TSkHandle); cdecl;
  sk_surface_get_canvas: function(ASurface: TSkHandle): TSkHandle; cdecl;
  sk_surfaceprops_new: function(AFlags: LongWord; AGeometry: LongInt): TSkHandle; cdecl;
  sk_surfaceprops_delete: procedure(AProps: TSkHandle); cdecl;

  sk_canvas_clear: procedure(ACanvas: TSkHandle; AColor: LongWord); cdecl;
  sk_canvas_save: function(ACanvas: TSkHandle): LongInt; cdecl;
  // ABounds pode ser nil. APaint diz a transparência da camada
  sk_canvas_save_layer: function(ACanvas: TSkHandle; ABounds: PSkRect;
    APaint: TSkHandle): LongInt; cdecl;
  sk_canvas_restore: procedure(ACanvas: TSkHandle); cdecl;
  sk_canvas_translate: procedure(ACanvas: TSkHandle; AX, AY: Single); cdecl;
  sk_canvas_scale: procedure(ACanvas: TSkHandle; AX, AY: Single); cdecl;
  sk_canvas_clip_rect_with_operation: procedure(ACanvas: TSkHandle; ARect: PSkRect;
    AOperation: LongInt; AAntialias: Boolean); cdecl;
  sk_canvas_draw_rect: procedure(ACanvas: TSkHandle; ARect: PSkRect; APaint: TSkHandle); cdecl;
  sk_canvas_draw_rrect: procedure(ACanvas, ARound, APaint: TSkHandle); cdecl;
  sk_canvas_draw_simple_text: procedure(ACanvas: TSkHandle; AText: Pointer; ALength: SizeUInt;
    AEncoding: LongInt; AX, AY: Single; AFont, APaint: TSkHandle); cdecl;

  sk_rrect_new: function: TSkHandle; cdecl;
  sk_rrect_delete: procedure(ARound: TSkHandle); cdecl;
  sk_rrect_set_rect_xy: procedure(ARound: TSkHandle; ARect: PSkRect; AX, AY: Single); cdecl;

  sk_paint_new: function: TSkHandle; cdecl;
  sk_paint_delete: procedure(APaint: TSkHandle); cdecl;
  sk_paint_set_antialias: procedure(APaint: TSkHandle; AValue: Boolean); cdecl;
  sk_paint_set_color: procedure(APaint: TSkHandle; AColor: LongWord); cdecl;
  sk_paint_set_style: procedure(APaint: TSkHandle; AStyle: LongInt); cdecl;
  sk_paint_set_stroke_width: procedure(APaint: TSkHandle; AWidth: Single); cdecl;
  sk_paint_set_maskfilter: procedure(APaint, AFilter: TSkHandle); cdecl;
  sk_maskfilter_new_blur: function(AStyle: LongInt; ASigma: Single): TSkHandle; cdecl;
  sk_maskfilter_unref: procedure(AFilter: TSkHandle); cdecl;

  sk_fontmgr_create_default: function: TSkHandle; cdecl;
  sk_fontmgr_match_family_style: function(AManager: TSkHandle; AName: PChar;
    AStyle: TSkHandle): TSkHandle; cdecl;
  // ALanguages pode ser nil. Devolve nil se nenhuma fonte tem a letra
  sk_fontmgr_match_family_style_character: function(AManager: TSkHandle; AName: PChar;
    AStyle: TSkHandle; ALanguages: PPChar; ALanguageCount, ACharacter: LongInt): TSkHandle; cdecl;
  sk_typeface_unref: procedure(ATypeface: TSkHandle); cdecl;
  sk_fontstyle_new: function(AWeight, AWidth, ASlant: LongInt): TSkHandle; cdecl;
  sk_fontstyle_delete: procedure(AStyle: TSkHandle); cdecl;
  sk_font_new_with_values: function(ATypeface: TSkHandle; ASize, AScaleX,
    ASkewX: Single): TSkHandle; cdecl;
  sk_font_set_edging: procedure(AFont: TSkHandle; AValue: LongInt); cdecl;
  sk_font_set_hinting: procedure(AFont: TSkHandle; AValue: LongInt); cdecl;
  sk_font_set_subpixel: procedure(AFont: TSkHandle; AValue: Boolean); cdecl;
  // 0: a fonte não tem a letra
  sk_font_unichar_to_glyph: function(AFont: TSkHandle; ACharacter: LongInt): Word; cdecl;
  sk_font_measure_text: function(AFont: TSkHandle; AText: Pointer; ALength: SizeUInt;
    AEncoding: LongInt; ABounds: PSkRect; APaint: TSkHandle): Single; cdecl;
  sk_font_get_metrics: function(AFont: TSkHandle; AMetrics: PSkFontMetrics): Single; cdecl;

{ Levanta um erro se a DLL não estiver lá ou se faltar uma função }
procedure NeedSkia;
{ O caminho do programa }
function ProgramFile: UnicodeString;

implementation

uses
  Windows, SysUtils, dynlibs;

var
  Loaded: TLibHandle = NilHandle;

{ O ParamStr vem na codificação do Windows, e o LMX muda o programa para UTF-8: uma pasta com
  acento não seria achada }
function ProgramFile: UnicodeString;
var
  Path: array[0..32767] of WideChar;
begin
  SetString(Result, PWideChar(@Path[0]), GetModuleFileNameW(0, @Path[0], Length(Path)));
end;

procedure NeedSkia;
var
  Handle: TLibHandle;

  procedure Find(out AFunction; const AName: String);
  begin
    Pointer(AFunction) := GetProcedureAddress(Handle, AName);
    if Pointer(AFunction) = nil then
      raise Exception.CreateFmt('A %s não tem a função %s.', [SkiaLibrary, AName]);
  end;

begin
  if Loaded <> NilHandle then
    Exit;
  // Do lado do programa primeiro, e não da pasta atual
  Handle := dynlibs.LoadLibrary(ExtractFilePath(ProgramFile) + UnicodeString(SkiaLibrary));
  if Handle = NilHandle then
    raise Exception.CreateFmt('Não achei a %s ao lado do programa.', [SkiaLibrary]);
  Find(sk_surface_new_raster_direct, 'sk_surface_new_raster_direct');
  Find(sk_surface_unref, 'sk_surface_unref');
  Find(sk_surface_get_canvas, 'sk_surface_get_canvas');
  Find(sk_surfaceprops_new, 'sk_surfaceprops_new');
  Find(sk_surfaceprops_delete, 'sk_surfaceprops_delete');
  Find(sk_canvas_clear, 'sk_canvas_clear');
  Find(sk_canvas_save, 'sk_canvas_save');
  Find(sk_canvas_save_layer, 'sk_canvas_save_layer');
  Find(sk_canvas_restore, 'sk_canvas_restore');
  Find(sk_canvas_translate, 'sk_canvas_translate');
  Find(sk_canvas_scale, 'sk_canvas_scale');
  Find(sk_canvas_clip_rect_with_operation, 'sk_canvas_clip_rect_with_operation');
  Find(sk_canvas_draw_rect, 'sk_canvas_draw_rect');
  Find(sk_canvas_draw_rrect, 'sk_canvas_draw_rrect');
  Find(sk_canvas_draw_simple_text, 'sk_canvas_draw_simple_text');
  Find(sk_rrect_new, 'sk_rrect_new');
  Find(sk_rrect_delete, 'sk_rrect_delete');
  Find(sk_rrect_set_rect_xy, 'sk_rrect_set_rect_xy');
  Find(sk_paint_new, 'sk_paint_new');
  Find(sk_paint_delete, 'sk_paint_delete');
  Find(sk_paint_set_antialias, 'sk_paint_set_antialias');
  Find(sk_paint_set_color, 'sk_paint_set_color');
  Find(sk_paint_set_style, 'sk_paint_set_style');
  Find(sk_paint_set_stroke_width, 'sk_paint_set_stroke_width');
  Find(sk_paint_set_maskfilter, 'sk_paint_set_maskfilter');
  Find(sk_maskfilter_new_blur, 'sk_maskfilter_new_blur');
  Find(sk_maskfilter_unref, 'sk_maskfilter_unref');
  Find(sk_fontmgr_create_default, 'sk_fontmgr_create_default');
  Find(sk_fontmgr_match_family_style, 'sk_fontmgr_match_family_style');
  Find(sk_fontmgr_match_family_style_character, 'sk_fontmgr_match_family_style_character');
  Find(sk_typeface_unref, 'sk_typeface_unref');
  Find(sk_fontstyle_new, 'sk_fontstyle_new');
  Find(sk_fontstyle_delete, 'sk_fontstyle_delete');
  Find(sk_font_new_with_values, 'sk_font_new_with_values');
  Find(sk_font_set_edging, 'sk_font_set_edging');
  Find(sk_font_set_hinting, 'sk_font_set_hinting');
  Find(sk_font_set_subpixel, 'sk_font_set_subpixel');
  Find(sk_font_unichar_to_glyph, 'sk_font_unichar_to_glyph');
  Find(sk_font_measure_text, 'sk_font_measure_text');
  Find(sk_font_get_metrics, 'sk_font_get_metrics');
  Loaded := Handle;
end;

end.
