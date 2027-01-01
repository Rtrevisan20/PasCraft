unit LMX.Skia.Canvas;

{$mode objfpc}{$H+}

{ A interface de desenho do LMX feita com o CraftSkia, sem nenhuma DLL }

interface

uses
  LMX.Canvas;

function CreateSkiaSurface(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single): ILMXCanvas;

implementation

uses
  CraftSkia;

type
  TCraftCanvas = class(TInterfacedObject, ILMXCanvas)
  private
    FCanvas: TSkiaCanvas;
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

function ToSkia(const ARect: TLMXRect): TSkiaRect; inline;
begin
  Result := SkiaRect(ARect.Left, ARect.Top, ARect.Right, ARect.Bottom);
end;

function ToSkia(const AFont: TLMXFontData): TSkiaFont;
begin
  Result := SkiaFont(AFont.Name, AFont.Size, AFont.Bold);
  Result.Italic := AFont.Italic;
  Result.Underline := AFont.Underline;
  Result.StrikeOut := AFont.StrikeOut;
end;

constructor TCraftCanvas.Create(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single);
begin
  inherited Create;
  FCanvas := TSkiaCanvas.Create(ABits, AWidth, AHeight, AStride, AScale);
end;

destructor TCraftCanvas.Destroy;
begin
  FCanvas.Free;
  inherited Destroy;
end;

procedure TCraftCanvas.Clear(AColor: TLMXColor);
begin
  FCanvas.Clear(AColor);
end;

procedure TCraftCanvas.Save;
begin
  FCanvas.Save;
end;

procedure TCraftCanvas.SaveOpacity(AOpacity: Single);
begin
  FCanvas.SaveOpacity(AOpacity);
end;

procedure TCraftCanvas.Restore;
begin
  FCanvas.Restore;
end;

procedure TCraftCanvas.Translate(AX, AY: Single);
begin
  FCanvas.Translate(AX, AY);
end;

procedure TCraftCanvas.ClipRect(const ARect: TLMXRect);
begin
  FCanvas.ClipRect(ToSkia(ARect));
end;

procedure TCraftCanvas.FillRound(const ARect: TLMXRect; ARadius: Single; AColor: TLMXColor);
begin
  FCanvas.FillRound(ToSkia(ARect), ARadius, AColor);
end;

procedure TCraftCanvas.StrokeRound(const ARect: TLMXRect; ARadius, AWidth: Single;
  AColor: TLMXColor);
begin
  FCanvas.StrokeRound(ToSkia(ARect), ARadius, AWidth, AColor);
end;

procedure TCraftCanvas.Shadow(const ARect: TLMXRect; ARadius, ABlur: Single;
  AColor: TLMXColor);
begin
  FCanvas.Shadow(ToSkia(ARect), ARadius, ABlur, AColor);
end;

procedure TCraftCanvas.DrawText(const AText: String; AX, AY: Single; const AFont: TLMXFontData;
  AColor: TLMXColor);
begin
  FCanvas.DrawText(AText, AX, AY, ToSkia(AFont), AColor);
end;

function TCraftCanvas.TextWidth(const AText: String; const AFont: TLMXFontData): Single;
begin
  Result := FCanvas.TextWidth(AText, ToSkia(AFont));
end;

procedure TCraftCanvas.FontHeight(const AFont: TLMXFontData; out AAscent, ADescent: Single);
begin
  FCanvas.FontHeight(ToSkia(AFont), AAscent, ADescent);
end;

function CreateSkiaSurface(ABits: Pointer; AWidth, AHeight, AStride: Integer;
  AScale: Single): ILMXCanvas;
begin
  Result := TCraftCanvas.Create(ABits, AWidth, AHeight, AStride, AScale);
end;

initialization
  LMXCreateSurface := @CreateSkiaSurface;

end.
