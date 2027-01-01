unit CraftSkia.Fonts;

{$mode objfpc}{$H+}
// Uma fonte com defeito pode trazer qualquer número. U8 e U16 conferem cada leitura
{$Q-}

{
  Lê as fontes TrueType (.ttf e .ttc) do sistema, sem nenhuma biblioteca: acha a família, mede as
  letras e dá o contorno delas. As letras coloridas são as de camadas (COLR versão 0).

  Não lê as fontes com contorno CFF, comuns em .otf: a procura passa para outra fonte.
}

interface

uses
  {$IFDEF WINDOWS}Windows, {$ENDIF}Classes, SysUtils, CraftSkia.Hints;

type
  TSkiaPoint = record
    X, Y: Single;
  end;

  { Um contorno já em linhas retas, fechado do último ponto para o primeiro }
  TSkiaContour = array of TSkiaPoint;
  TSkiaOutline = array of TSkiaContour;

  TSkiaGlyphLayer = record
    Glyph: Integer;
    Color: Cardinal;   // $AARRGGBB
    Own: Boolean;      // a cor é a do texto
  end;
  TSkiaGlyphLayers = array of TSkiaGlyphLayer;

  { Os pontos de uma letra, em pontos da tela e com o Y para cima }
  TPoints = class
  public
    X, Y: array of Double;
    OnLine: array of Boolean;
    Ends: TSkiaIntegers;
  end;

  { TSkiaTypeface: uma fonte aberta. As medidas são em unidades da fonte, com o Y para cima }

  TSkiaTypeface = class
  private
    FData: TBytes;
    FStart: Integer;
    FGlyf, FLoca, FHmtx, FCmap, FColr, FCpal: Integer;
    FColrSize, FCmapFormat, FWide, FGlyphs: Integer;
    FLongLoca, FSymbol: Boolean;
    FLatin: array[0..255] of Integer;
    FMaxp: Integer;
    FHinters: array of TSkiaHinter;
    FSizes: array of Single;
    FNextHinter: Integer;
    function U8(AOffset: Integer): Integer; inline;
    function U16(AOffset: Integer): Integer; inline;
    function S16(AOffset: Integer): Integer; inline;
    function U32(AOffset: Integer): Cardinal; inline;
    function Table(const ATag: String; out ASize: Integer): Integer;
    procedure ChooseCmap;
    function Lookup(ACharacter: Cardinal): Integer;
    function GlyphOffset(AGlyph: Integer): Integer;
    function Bytes(const ATag: String): TBytes;
    function HinterFor(ASize: Single): TSkiaHinter;
    procedure Load(AGlyph, ADepth: Integer; AScale: Double; AHinter: TSkiaHinter; APoints: TPoints);
  public
    UnitsPerEm: Integer;
    Ascent, Descent: Integer;                 // os dois positivos
    UnderlinePosition, UnderlineThickness: Integer;
    StrikeoutPosition, StrikeoutThickness: Integer;
    XHeight, CapHeight: Integer;              // zero: a fonte não diz
    constructor Create(const AFile: String; AIndex: Integer);
    destructor Destroy; override;
    // Zero: a fonte não tem a letra
    function GlyphOf(ACharacter: Cardinal): Integer;
    function Advance(AGlyph: Integer): Integer;
    // ASize: a altura da fonte em pontos da tela. Em pontos da tela, com o Y para cima
    function Outline(AGlyph: Integer; ASize: Single): TSkiaOutline;
    // Vazio: a letra tem uma cor só
    function Layers(AGlyph: Integer): TSkiaGlyphLayers;
  end;

{ A fonte da família, no estilo mais próximo. nil: não há nenhuma com este nome }
function SkiaMatchFamily(const AFamily: String; ABold, AItalic: Boolean): TSkiaTypeface;
{ Uma fonte do sistema que tenha a letra, ou nil }
function SkiaMatchCharacter(ACharacter: Cardinal; ABold, AItalic: Boolean): TSkiaTypeface;
{ A fonte de quem não achou a pedida, ou nil se não há nenhuma }
function SkiaDefaultTypeface(ABold, AItalic: Boolean): TSkiaTypeface;

implementation

uses
  Math;

type
  { Um arquivo do sistema, do qual só se leu o nome }
  TFontEntry = record
    FileName: String;
    Index: Integer;
    Names: String;      // #10 entre os nomes, em minúsculas
    Weight: Integer;
    Italic: Boolean;
    Face: TSkiaTypeface;
    Bad, Old: Boolean;
  end;

  { Um arquivo que o Windows diz ter, com o nome por extenso }
  TInstalled = record
    Name, FileName: String;
    Read: Boolean;
  end;

var
  Entries: array of TFontEntry;
  Installed: array of TInstalled;
  Listed: Boolean = False;
  Scanned: Boolean = False;

{ Própria porque no Linux a do Free Pascal pediria a biblioteca do C }
function Lower(const AText: UnicodeString): UnicodeString;
var
  I: Integer;
begin
  Result := AText;
  for I := 1 to Length(Result) do
    case Ord(Result[I]) of
      $41..$5A, $C0..$D6, $D8..$DE, $391..$3A9, $410..$42F: Result[I] := WideChar(Ord(Result[I]) + 32);
      $400..$40F: Result[I] := WideChar(Ord(Result[I]) + 80);
    end;
end;

{ TSkiaTypeface }

function TSkiaTypeface.U8(AOffset: Integer): Integer;
begin
  Result := 0;
  // Uma fonte com defeito não pode derrubar o programa
  if (AOffset >= 0) and (AOffset < Length(FData)) then
    Result := FData[AOffset];
end;

function TSkiaTypeface.U16(AOffset: Integer): Integer;
begin
  Result := 0;
  if (AOffset >= 0) and (AOffset < Length(FData) - 1) then
    Result := FData[AOffset] shl 8 or FData[AOffset + 1];
end;

function TSkiaTypeface.S16(AOffset: Integer): Integer;
begin
  Result := SmallInt(U16(AOffset));
end;

function TSkiaTypeface.U32(AOffset: Integer): Cardinal;
begin
  Result := Cardinal(U16(AOffset)) shl 16 or Cardinal(U16(AOffset + 2));
end;

function TSkiaTypeface.Table(const ATag: String; out ASize: Integer): Integer;
var
  I, At: Integer;
begin
  Result := 0;
  ASize := 0;
  for I := 0 to U16(FStart + 4) - 1 do
  begin
    At := FStart + 12 + I * 16;
    if (U8(At) = Ord(ATag[1])) and (U8(At + 1) = Ord(ATag[2])) and (U8(At + 2) = Ord(ATag[3]))
      and (U8(At + 3) = Ord(ATag[4])) then
    begin
      // Com um defeito no arquivo, a tabela não existe
      if (U32(At + 8) >= Cardinal(Length(FData))) or (U32(At + 12) > Cardinal(Length(FData)) - U32(At + 8)) then
        Exit;
      ASize := Integer(U32(At + 12));
      Exit(Integer(U32(At + 8)));
    end;
  end;
end;

constructor TSkiaTypeface.Create(const AFile: String; AIndex: Integer);
var
  Stream: TFileStream;
  Head, Hhea, Maxp, Os2, Post, Size: Integer;
begin
  inherited Create;
  Stream := TFileStream.Create(AFile, fmOpenRead or fmShareDenyNone);
  try
    SetLength(FData, Stream.Size);
    if Length(FData) > 0 then
      Stream.ReadBuffer(FData[0], Length(FData));
  finally
    Stream.Free;
  end;
  if U32(0) = $74746366 then // ttcf
    FStart := Integer(U32(12 + 4 * AIndex));
  Head := Table('head', Size);
  Hhea := Table('hhea', Size);
  Maxp := Table('maxp', Size);
  FMaxp := Maxp;
  Os2 := Table('OS/2', Size);
  Post := Table('post', Size);
  FGlyf := Table('glyf', Size);
  FLoca := Table('loca', Size);
  FHmtx := Table('hmtx', Size);
  FCmap := Table('cmap', Size);
  FCpal := Table('CPAL', Size);
  FColr := Table('COLR', FColrSize);
  if (Head = 0) or (Hhea = 0) or (Maxp = 0) or (FGlyf = 0) or (FLoca = 0) or (FHmtx = 0) or (FCmap = 0) then
    raise Exception.CreateFmt('%s não é uma fonte TrueType.', [ExtractFileName(AFile)]);
  UnitsPerEm := Max(U16(Head + 18), 16);
  FLongLoca := S16(Head + 50) <> 0;
  FGlyphs := U16(Maxp + 4);
  FWide := Max(U16(Hhea + 34), 1);
  Ascent := S16(Hhea + 4);
  Descent := -S16(Hhea + 6);
  if Os2 <> 0 then
  begin
    // O mesmo que o Windows usa: as medidas tipográficas, se a fonte pedir, ou as do Windows
    if U16(Os2 + 62) and $80 <> 0 then
    begin
      Ascent := S16(Os2 + 68);
      Descent := -S16(Os2 + 70);
    end
    else if U16(Os2 + 74) + U16(Os2 + 76) > 0 then
    begin
      Ascent := U16(Os2 + 74);
      Descent := U16(Os2 + 76);
    end;
    StrikeoutThickness := S16(Os2 + 26);
    StrikeoutPosition := S16(Os2 + 28);
    if U16(Os2) >= 2 then
    begin
      XHeight := S16(Os2 + 86);
      CapHeight := S16(Os2 + 88);
    end;
  end;
  if Post <> 0 then
  begin
    UnderlinePosition := S16(Post + 8);
    UnderlineThickness := S16(Post + 10);
  end;
  ChooseCmap;
  for Size := 0 to 255 do
    FLatin[Size] := Lookup(Size);
end;

{ A tabela que liga as letras aos desenhos. A de 32 bits tem os emojis }
procedure TSkiaTypeface.ChooseCmap;
var
  I, At, Format, Platform_, Encoding, Score, Best, Chosen: Integer;
begin
  Best := 0;
  Chosen := 0;
  for I := 0 to U16(FCmap + 2) - 1 do
  begin
    Platform_ := U16(FCmap + 4 + I * 8);
    Encoding := U16(FCmap + 6 + I * 8);
    At := FCmap + Integer(U32(FCmap + 8 + I * 8));
    Format := U16(At);
    Score := 0;
    if Format = 12 then
      Score := 4
    else if (Format = 4) and ((Platform_ = 0) or (Platform_ = 3) and (Encoding = 1)) then
      Score := 3
    else if (Format = 4) and (Platform_ = 3) and (Encoding = 0) then
      Score := 2;
    if Score > Best then
    begin
      Best := Score;
      Chosen := At;
      FCmapFormat := Format;
      FSymbol := Score = 2;
    end;
  end;
  FCmap := Chosen;
end;

function TSkiaTypeface.Lookup(ACharacter: Cardinal): Integer;
var
  Low_, High_, Middle, Count, At, Range: Integer;
  First: Cardinal;
begin
  Result := 0;
  if FCmap = 0 then
    Exit;
  if FCmapFormat = 12 then
  begin
    Low_ := 0;
    High_ := Integer(U32(FCmap + 12)) - 1;
    while Low_ <= High_ do
    begin
      Middle := (Low_ + High_) div 2;
      At := FCmap + 16 + Middle * 12;
      if ACharacter < U32(At) then
        High_ := Middle - 1
      else if ACharacter > U32(At + 4) then
        Low_ := Middle + 1
      else
        Exit(Integer(U32(At + 8) + ACharacter - U32(At)));
    end;
    Exit;
  end;
  if ACharacter > $FFFF then
    Exit;
  Count := U16(FCmap + 6) div 2;
  Low_ := 0;
  High_ := Count - 1;
  // O primeiro trecho que termina na letra ou depois dela
  while Low_ < High_ do
  begin
    Middle := (Low_ + High_) div 2;
    if Cardinal(U16(FCmap + 14 + Middle * 2)) < ACharacter then
      Low_ := Middle + 1
    else
      High_ := Middle;
  end;
  First := Cardinal(U16(FCmap + 16 + Count * 2 + Low_ * 2));
  if (ACharacter < First) or (ACharacter > Cardinal(U16(FCmap + 14 + Low_ * 2))) then
    Exit;
  At := FCmap + 16 + Count * 6 + Low_ * 2;
  Range := U16(At);
  if Range <> 0 then
  begin
    Result := U16(At + Range + Integer(ACharacter - First) * 2);
    if Result = 0 then
      Exit;
  end
  else
    Result := Integer(ACharacter);
  Result := (Result + U16(FCmap + 16 + Count * 4 + Low_ * 2)) and $FFFF;
end;

function TSkiaTypeface.GlyphOf(ACharacter: Cardinal): Integer;
begin
  if ACharacter < 256 then
    Result := FLatin[ACharacter]
  else
    Result := Lookup(ACharacter);
  // As fontes de símbolos põem as letras em $F000
  if (Result = 0) and FSymbol and (ACharacter < 256) then
    Result := Lookup($F000 + ACharacter);
  if (Result < 0) or (Result >= FGlyphs) then
    Result := 0;
end;

function TSkiaTypeface.Advance(AGlyph: Integer): Integer;
begin
  Result := U16(FHmtx + Min(AGlyph, FWide - 1) * 4);
end;

{ Zero: não há desenho, como no espaço }
function TSkiaTypeface.GlyphOffset(AGlyph: Integer): Integer;
var
  First, Last: Integer;
begin
  Result := 0;
  if (AGlyph < 0) or (AGlyph >= FGlyphs) then
    Exit;
  if FLongLoca then
  begin
    First := Integer(U32(FLoca + AGlyph * 4));
    Last := Integer(U32(FLoca + AGlyph * 4 + 4));
  end
  else
  begin
    First := U16(FLoca + AGlyph * 2) * 2;
    Last := U16(FLoca + AGlyph * 2 + 2) * 2;
  end;
  if Last > First then
    Result := FGlyf + First;
end;

destructor TSkiaTypeface.Destroy;
var
  Hinter: TSkiaHinter;
begin
  for Hinter in FHinters do
    Hinter.Free;
  inherited Destroy;
end;

function TSkiaTypeface.Bytes(const ATag: String): TBytes;
var
  At, Size: Integer;
begin
  Result := nil;
  At := Table(ATag, Size);
  if (At > 0) and (Size > 0) then
    Result := Copy(FData, At, Size);
end;

{ Os ajustes da fonte para um tamanho. nil: ela não os tem }
function TSkiaTypeface.HinterFor(ASize: Single): TSkiaHinter;
const
  MaxSizes = 16;
var
  I, At, Size: Integer;
  Control: TSkiaIntegers;
begin
  for I := 0 to High(FSizes) do
    if FSizes[I] = ASize then
      Exit(FHinters[I]);
  // Só os últimos: um programa que muda a escala ocuparia cada vez mais memória
  if Length(FSizes) < MaxSizes then
  begin
    SetLength(FSizes, Length(FSizes) + 1);
    SetLength(FHinters, Length(FSizes));
  end;
  I := FNextHinter;
  FNextHinter := (FNextHinter + 1) mod MaxSizes;
  FreeAndNil(FHinters[I]);
  FSizes[I] := ASize;
  Result := nil;
  if Table('fpgm', Size) + Table('prep', Size) = 0 then
    Exit;
  At := Table('cvt ', Size);
  Control := nil;
  SetLength(Control, Size div 2);
  for Size := 0 to High(Control) do
    Control[Size] := S16(At + Size * 2);
  Result := TSkiaHinter.Create(Bytes('fpgm'), Bytes('prep'), Control, ASize * 64 / UnitsPerEm,
    Round(ASize), U16(FMaxp + 20), U16(FMaxp + 18), U16(FMaxp + 24), U16(FMaxp + 16));
  if not Result.Works then
    FreeAndNil(Result);
  FHinters[I] := Result;
end;

{ Os pontos da letra, já com o ajuste. AScale: de unidades da fonte para pontos da tela }
procedure TSkiaTypeface.Load(AGlyph, ADepth: Integer; AScale: Double; AHinter: TSkiaHinter;
  APoints: TPoints);

  { Passa as instruções que vêm em AAt pelos pontos a partir de AFirst }
  procedure Hint(AAt, AFirst, AFirstEnd: Integer; AComposite: Boolean; const AUnitX, AUnitY: TSkiaIntegers);
  var
    Zone: TSkiaZone;
    Code: TBytes;
    I, Count: Integer;
  begin
    if (AHinter = nil) or (U16(AAt) = 0) then
      Exit;
    Code := Copy(FData, AAt + 2, U16(AAt));
    Zone := TSkiaZone.Create;
    try
      Count := Length(APoints.X) - AFirst;
      // Mais quatro, que marcam a largura e a altura da letra
      Zone.SetCount(Count + 4);
      for I := 0 to Count - 1 do
      begin
        Zone.X[I] := Round(APoints.X[AFirst + I] * 64);
        Zone.Y[I] := Round(APoints.Y[AFirst + I] * 64);
        Zone.OnLine[I] := Ord(APoints.OnLine[AFirst + I]);
        if not AComposite then
        begin
          Zone.UnitX[I] := AUnitX[I];
          Zone.UnitY[I] := AUnitY[I];
        end;
      end;
      Zone.UnitX[Count + 1] := Advance(AGlyph);
      Zone.X[Count + 1] := Round(Zone.UnitX[Count + 1] * AScale * 64);
      if AComposite then
      begin
        Zone.UnitX := Copy(Zone.X);
        Zone.UnitY := Copy(Zone.Y);
      end;
      Zone.FromX := Copy(Zone.X);
      Zone.FromY := Copy(Zone.Y);
      SetLength(Zone.Ends, Length(APoints.Ends) - AFirstEnd);
      for I := 0 to High(Zone.Ends) do
        Zone.Ends[I] := APoints.Ends[AFirstEnd + I] - AFirst;
      if AHinter.Hint(Zone, Code, AComposite) then
        for I := 0 to Count - 1 do
        begin
          APoints.Y[AFirst + I] := Zone.Y[I] / 64;
          APoints.OnLine[AFirst + I] := Zone.OnLine[I] <> 0;
        end;
    finally
      Zone.Free;
    end;
  end;

  procedure Simple(AOffset, AContours: Integer);
  var
    I, J, N, Count, First, FirstEnd, Code: Integer;
    Flag: Byte;
    Flags: TBytes;
    Xs, Ys: TSkiaIntegers;

    procedure Read(var AValues: TSkiaIntegers; AShort, ASame: Byte);
    var
      K, Value: Integer;
    begin
      Value := 0;
      for K := 0 to Count - 1 do
      begin
        if Flags[K] and AShort <> 0 then
        begin
          if Flags[K] and ASame <> 0 then
            Inc(Value, U8(N))
          else
            Dec(Value, U8(N));
          Inc(N);
        end
        else if Flags[K] and ASame = 0 then
        begin
          Inc(Value, S16(N));
          Inc(N, 2);
        end;
        AValues[K] := Value;
      end;
    end;

  begin
    Count := U16(AOffset + 8 + AContours * 2) + 1;
    Code := AOffset + 10 + AContours * 2;
    N := Code + 2 + U16(Code);
    Flags := nil;
    Xs := nil;
    Ys := nil;
    SetLength(Flags, Count);
    SetLength(Xs, Count);
    SetLength(Ys, Count);
    I := 0;
    while I < Count do
    begin
      Flag := U8(N);
      Inc(N);
      Flags[I] := Flag;
      Inc(I);
      if Flag and 8 <> 0 then
      begin
        for J := 1 to U8(N) do
          if I < Count then
          begin
            Flags[I] := Flag;
            Inc(I);
          end;
        Inc(N);
      end;
    end;
    Read(Xs, 2, 16);
    Read(Ys, 4, 32);
    First := Length(APoints.X);
    SetLength(APoints.X, First + Count);
    SetLength(APoints.Y, First + Count);
    SetLength(APoints.OnLine, First + Count);
    for I := 0 to Count - 1 do
    begin
      APoints.X[First + I] := Xs[I] * AScale;
      APoints.Y[First + I] := Ys[I] * AScale;
      APoints.OnLine[First + I] := Flags[I] and 1 <> 0;
    end;
    FirstEnd := Length(APoints.Ends);
    SetLength(APoints.Ends, FirstEnd + AContours);
    J := 0;
    for I := 0 to AContours - 1 do
    begin
      // Com um defeito na fonte, os fins poderiam voltar ou passar do último ponto
      J := EnsureRange(U16(AOffset + 10 + I * 2), J, Count - 1);
      APoints.Ends[FirstEnd + I] := First + J;
    end;
    Hint(Code, First, FirstEnd, False, Xs, Ys);
  end;

  { Uma letra feita de outras, como o "ã" }
  procedure Composite(AOffset: Integer);
  var
    N, I, Flag, Part, First, FirstEnd, Start, One, Two: Integer;
    A, B, C, D, DX, DY, X, Y: Double;
  begin
    N := AOffset + 10;
    First := Length(APoints.X);
    FirstEnd := Length(APoints.Ends);
    repeat
      Flag := U16(N);
      Part := U16(N + 2);
      Inc(N, 4);
      if Flag and 1 <> 0 then
      begin
        One := S16(N);
        Two := S16(N + 2);
        Inc(N, 4);
      end
      else
      begin
        One := ShortInt(U8(N));
        Two := ShortInt(U8(N + 1));
        Inc(N, 2);
      end;
      A := 1;
      B := 0;
      C := 0;
      D := 1;
      if Flag and 8 <> 0 then
      begin
        A := S16(N) / 16384;
        D := A;
        Inc(N, 2);
      end
      else if Flag and $40 <> 0 then
      begin
        A := S16(N) / 16384;
        D := S16(N + 2) / 16384;
        Inc(N, 4);
      end
      else if Flag and $80 <> 0 then
      begin
        A := S16(N) / 16384;
        B := S16(N + 2) / 16384;
        C := S16(N + 4) / 16384;
        D := S16(N + 6) / 16384;
        Inc(N, 8);
      end;
      Start := Length(APoints.X);
      Load(Part, ADepth + 1, AScale, AHinter, APoints);
      for I := Start to High(APoints.X) do
      begin
        X := APoints.X[I];
        Y := APoints.Y[I];
        APoints.X[I] := A * X + C * Y;
        APoints.Y[I] := B * X + D * Y;
      end;
      if Flag and 2 <> 0 then
      begin
        DX := One * AScale;
        DY := Two * AScale;
        if (Flag and 4 <> 0) and (AHinter <> nil) then
          DY := Round(DY);
      end
      else
      begin
        // Aqui os números são dois pontos que devem coincidir
        if Flag and 1 = 0 then
        begin
          One := One and $FF;
          Two := Two and $FF;
        end;
        DX := 0;
        DY := 0;
        if (One >= 0) and (Two >= 0) and (First + One < Start) and (Start + Two < Length(APoints.X)) then
        begin
          DX := APoints.X[First + One] - APoints.X[Start + Two];
          DY := APoints.Y[First + One] - APoints.Y[Start + Two];
        end;
      end;
      for I := Start to High(APoints.X) do
      begin
        APoints.X[I] := APoints.X[I] + DX;
        APoints.Y[I] := APoints.Y[I] + DY;
      end;
    until (Flag and $20 = 0) or (N >= Length(FData));
    if Flag and $100 <> 0 then
      Hint(N, First, FirstEnd, True, nil, nil);
  end;

var
  Offset, Contours: Integer;
begin
  Offset := GlyphOffset(AGlyph);
  if (Offset = 0) or (ADepth > 6) then
    Exit;
  Contours := S16(Offset);
  if Contours > 0 then
    Simple(Offset, Contours)
  else if Contours < 0 then
    Composite(Offset);
end;

function TSkiaTypeface.Outline(AGlyph: Integer; ASize: Single): TSkiaOutline;
const
  // O quanto uma curva pode se afastar das retas que a desenham
  Tolerance = 0.05;
var
  Points: TPoints;
  Line: TSkiaContour;
  Used: Integer;

  function At(AIndex: Integer): TSkiaPoint;
  begin
    Result.X := Points.X[AIndex];
    Result.Y := Points.Y[AIndex];
  end;

  function Middle(const AOne, AOther: TSkiaPoint): TSkiaPoint;
  begin
    Result.X := (AOne.X + AOther.X) / 2;
    Result.Y := (AOne.Y + AOther.Y) / 2;
  end;

  procedure Put(const APoint: TSkiaPoint);
  begin
    if Used = Length(Line) then
      SetLength(Line, Used * 2 + 16);
    Line[Used] := APoint;
    Inc(Used);
  end;

  procedure Curve(const AFrom, AControl, ATo: TSkiaPoint);
  var
    I, Count: Integer;
    T, Away: Single;
    Point: TSkiaPoint;
  begin
    Away := Hypot(AFrom.X - 2 * AControl.X + ATo.X, AFrom.Y - 2 * AControl.Y + ATo.Y) / 4;
    Count := EnsureRange(Ceil(Sqrt(Away / Tolerance)), 1, 32);
    for I := 1 to Count do
    begin
      T := I / Count;
      Point.X := Sqr(1 - T) * AFrom.X + 2 * T * (1 - T) * AControl.X + T * T * ATo.X;
      Point.Y := Sqr(1 - T) * AFrom.Y + 2 * T * (1 - T) * AControl.Y + T * T * ATo.Y;
      Put(Point);
    end;
  end;

  { Os pontos de AFirst a ALast, alguns na linha e outros puxando a curva }
  procedure Contour(AFirst, ALast: Integer);
  var
    I, Index, Count, Begin_, Steps: Integer;
    Start, Last, Control, Point: TSkiaPoint;
    Pending: Boolean;
  begin
    Count := ALast - AFirst + 1;
    if Count < 2 then
      Exit;
    Begin_ := 0;
    while (Begin_ < Count) and not Points.OnLine[AFirst + Begin_] do
      Inc(Begin_);
    if Begin_ < Count then
    begin
      Start := At(AFirst + Begin_);
      Inc(Begin_);
      Steps := Count - 1;
    end
    else
    begin
      // Nenhum ponto na linha: começa entre dois deles
      Start := Middle(At(ALast), At(AFirst));
      Begin_ := 0;
      Steps := Count;
    end;
    Used := 0;
    Put(Start);
    Last := Start;
    Control := Start;
    Pending := False;
    for I := 0 to Steps - 1 do
    begin
      Index := AFirst + (Begin_ + I) mod Count;
      Point := At(Index);
      if Points.OnLine[Index] then
      begin
        if Pending then
          Curve(Last, Control, Point)
        else
          Put(Point);
        Last := Point;
        Pending := False;
      end
      else
      begin
        if Pending then
        begin
          Curve(Last, Control, Middle(Control, Point));
          Last := Middle(Control, Point);
        end;
        Control := Point;
        Pending := True;
      end;
    end;
    if Pending then
      Curve(Last, Control, Start);
    SetLength(Result, Length(Result) + 1);
    Result[High(Result)] := Copy(Line, 0, Used);
  end;

var
  I, First: Integer;
begin
  Result := nil;
  Line := nil;
  Points := TPoints.Create;
  try
    Load(AGlyph, 0, ASize / UnitsPerEm, HinterFor(ASize), Points);
    First := 0;
    for I := 0 to High(Points.Ends) do
    begin
      Contour(First, Points.Ends[I]);
      First := Points.Ends[I] + 1;
    end;
  finally
    Points.Free;
  end;
end;

function TSkiaTypeface.Layers(AGlyph: Integer): TSkiaGlyphLayers;
var
  Low_, High_, Middle, At, First, I, Entry: Integer;
begin
  Result := nil;
  if (FColr = 0) or (FCpal = 0) then
    Exit;
  Low_ := 0;
  High_ := U16(FColr + 2) - 1;
  while Low_ <= High_ do
  begin
    Middle := (Low_ + High_) div 2;
    At := FColr + Integer(U32(FColr + 4)) + Middle * 6;
    if AGlyph < U16(At) then
      High_ := Middle - 1
    else if AGlyph > U16(At) then
      Low_ := Middle + 1
    else
    begin
      First := FColr + Integer(U32(FColr + 8)) + U16(At + 2) * 4;
      SetLength(Result, U16(At + 4));
      for I := 0 to High(Result) do
      begin
        Result[I].Glyph := U16(First + I * 4);
        Entry := U16(First + I * 4 + 2);
        Result[I].Own := Entry = $FFFF;
        // As cores vêm em azul, verde, vermelho e opacidade
        Entry := FCpal + Integer(U32(FCpal + 8)) + (U16(FCpal + 12) + Entry) * 4;
        Result[I].Color := Cardinal(U8(Entry + 3)) shl 24 or Cardinal(U8(Entry + 2)) shl 16
          or Cardinal(U8(Entry + 1)) shl 8 or Cardinal(U8(Entry));
      end;
      Exit;
    end;
  end;
end;

{ As fontes do sistema }

procedure ReadEntry(AStream: TStream; const AFile: String; AIndex: Integer; AStart: Cardinal);

  function Long(AOffset: Int64): Cardinal;
  begin
    AStream.Position := AOffset;
    Result := BEtoN(AStream.ReadDWord);
  end;

  function Short(AOffset: Int64): Integer;
  begin
    AStream.Position := AOffset;
    Result := BEtoN(AStream.ReadWord);
  end;

var
  Directory, Names, Text: array of Byte;
  Count, I, J, Offset, Size, Store, Kind: Integer;
  NameAt, NameSize, Os2, Glyf: Cardinal;
  Tag: String[4];
  Entry: TFontEntry;
  Wide: UnicodeString;
begin
  Count := Short(AStart + 4);
  if (Count = 0) or (Count > 200) then
    Exit;
  Directory := nil;
  SetLength(Directory, Count * 16);
  AStream.Position := AStart + 12;
  AStream.ReadBuffer(Directory[0], Length(Directory));
  NameAt := 0;
  NameSize := 0;
  Os2 := 0;
  Glyf := 0;
  for I := 0 to Count - 1 do
  begin
    SetLength(Tag, 4);
    Move(Directory[I * 16], Tag[1], 4);
    if Tag = 'name' then
    begin
      NameAt := BEtoN(PCardinal(@Directory[I * 16 + 8])^);
      NameSize := BEtoN(PCardinal(@Directory[I * 16 + 12])^);
    end
    else if Tag = 'OS/2' then
      Os2 := BEtoN(PCardinal(@Directory[I * 16 + 8])^)
    else if Tag = 'glyf' then
      Glyf := 1;
  end;
  if (Glyf = 0) or (NameAt = 0) or (NameSize < 6) or (NameSize > 1 shl 20) then
    Exit;
  Names := nil;
  SetLength(Names, NameSize);
  AStream.Position := NameAt;
  AStream.ReadBuffer(Names[0], NameSize);
  Entry := Default(TFontEntry);
  Entry.FileName := AFile;
  Entry.Index := AIndex;
  Entry.Weight := 400;
  Entry.Names := #10;
  Store := Names[4] shl 8 or Names[5];
  for I := 0 to (Names[2] shl 8 or Names[3]) - 1 do
  begin
    J := 6 + I * 12;
    if J + 12 > Length(Names) then
      Break;
    Kind := Names[J + 6] shl 8 or Names[J + 7];
    Size := Names[J + 8] shl 8 or Names[J + 9];
    Offset := Store + (Names[J + 10] shl 8 or Names[J + 11]);
    // A família, como o Windows a mostra e a completa. Só os nomes em Unicode
    if not (Kind in [1, 16]) or not (Names[J + 1] in [0, 3]) or (Offset + Size > Length(Names)) then
      Continue;
    Text := Copy(Names, Offset, Size);
    SetLength(Wide, Size div 2);
    for Count := 1 to Length(Wide) do
      Wide[Count] := WideChar(Text[Count * 2 - 2] shl 8 or Text[Count * 2 - 1]);
    Entry.Names := Entry.Names + UTF8Encode(Lower(Wide)) + #10;
  end;
  if Os2 <> 0 then
  begin
    Entry.Weight := Short(Os2 + 4);
    Entry.Italic := Short(Os2 + 62) and 1 <> 0;
  end;
  for I := 0 to High(Entries) do
    if Entries[I].Old and (Entries[I].Index = AIndex) and SameText(Entries[I].FileName, AFile) then
      Exit;
  Insert(Entry, Entries, Length(Entries));
end;

procedure ReadFile(const AFile: String);
var
  Stream: TFileStream;
  I: Integer;
  Starts: array of Cardinal;
begin
  try
    Stream := TFileStream.Create(AFile, fmOpenRead or fmShareDenyNone);
    try
      if BEtoN(Stream.ReadDWord) = $74746366 then
      begin
        Stream.Position := 8;
        Starts := nil;
        SetLength(Starts, Min(BEtoN(Stream.ReadDWord), 64));
        for I := 0 to High(Starts) do
          Starts[I] := BEtoN(Stream.ReadDWord);
        for I := 0 to High(Starts) do
          ReadEntry(Stream, AFile, I, Starts[I]);
      end
      else
        ReadEntry(Stream, AFile, 0, 0);
    finally
      Stream.Free;
    end;
  except
    // Um arquivo com defeito, ou sem permissão, só fica de fora
    on E: Exception do ;
  end;
end;

procedure ScanFolder(const AFolder: String; ADepth: Integer);
var
  Search: TSearchRec;
  Path: String;
begin
  if (AFolder = '') or (ADepth > 5) then
    Exit;
  Path := IncludeTrailingPathDelimiter(AFolder);
  if FindFirst(Path + '*', faAnyFile, Search) = 0 then
  try
    repeat
      if (Search.Name = '.') or (Search.Name = '..') then
        Continue;
      if Search.Attr and faDirectory <> 0 then
        ScanFolder(Path + Search.Name, ADepth + 1)
      else
        case LowerCase(ExtractFileExt(Search.Name)) of
          '.ttf', '.ttc', '.otf': ReadFile(Path + Search.Name);
        end;
    until FindNext(Search) <> 0;
  finally
    FindClose(Search);
  end;
end;

procedure Scan;
var
  Known: Integer;
begin
  if Scanned then
    Exit;
  Scanned := True;
  // Os que já foram abertos ficam: há quem use
  for Known := 0 to High(Entries) do
    Entries[Known].Old := True;
  {$IFDEF WINDOWS}
  ScanFolder(GetEnvironmentVariable('SystemRoot') + '\Fonts', 0);
  ScanFolder(GetEnvironmentVariable('LOCALAPPDATA') + '\Microsoft\Windows\Fonts', 0);
  {$ELSE}
  ScanFolder('/system/fonts', 0);
  ScanFolder('/usr/share/fonts', 0);
  ScanFolder('/usr/local/share/fonts', 0);
  ScanFolder('/System/Library/Fonts', 0);
  ScanFolder('/Library/Fonts', 0);
  ScanFolder(GetEnvironmentVariable('HOME') + '/.fonts', 0);
  ScanFolder(GetEnvironmentVariable('HOME') + '/.local/share/fonts', 0);
  {$ENDIF}
end;

{ Lê os arquivos da família. Abrir todos os do sistema leva meio segundo }
procedure ReadFamily(const AFamily: String);
{$IFDEF WINDOWS}
const
  Key: UnicodeString = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts';

  procedure List(ARoot: HKEY);
  var
    Handle: HKEY;
    Index, NameSize, DataSize, Kind: DWORD;
    Name, Data: array[0..1023] of WideChar;
    Item: TInstalled;
  begin
    if RegOpenKeyExW(ARoot, PWideChar(Key), 0, KEY_READ, Handle) <> ERROR_SUCCESS then
      Exit;
    Index := 0;
    repeat
      NameSize := Length(Name);
      DataSize := SizeOf(Data) - 2;
      FillChar(Data, SizeOf(Data), 0);
      Kind := 0;
      if RegEnumValueW(Handle, Index, Name, NameSize, nil, @Kind, @Data, @DataSize) <> ERROR_SUCCESS then
        Break;
      Inc(Index);
      if Kind <> REG_SZ then
        Continue;
      Item := Default(TInstalled);
      Item.Name := UTF8Encode(Lower(UnicodeString(PWideChar(@Name))));
      Item.FileName := UTF8Encode(UnicodeString(PWideChar(@Data)));
      if ExtractFilePath(Item.FileName) = '' then
        Item.FileName := GetEnvironmentVariable('SystemRoot') + '\Fonts\' + Item.FileName;
      Insert(Item, Installed, Length(Installed));
    until False;
    RegCloseKey(Handle);
  end;

var
  I, J: Integer;
begin
  if Scanned then
    Exit;
  if not Listed then
  begin
    Listed := True;
    List(HKEY_LOCAL_MACHINE);
    List(HKEY_CURRENT_USER);
  end;
  for I := 0 to High(Installed) do
    if not Installed[I].Read and (Pos(AFamily, Installed[I].Name) > 0) then
    begin
      // O mesmo arquivo pode estar com mais de um nome
      for J := 0 to High(Installed) do
        if Installed[J].FileName = Installed[I].FileName then
          Installed[J].Read := True;
      ReadFile(Installed[I].FileName);
    end;
end;
{$ELSE}
begin
  Scan;
end;
{$ENDIF}

function Open(AEntry: Integer): TSkiaTypeface;
begin
  with Entries[AEntry] do
  begin
    if (Face = nil) and not Bad then
      try
        Face := TSkiaTypeface.Create(FileName, Index);
      except
        on E: Exception do
          Bad := True;
      end;
    Result := Face;
  end;
end;

{ AAll: procura em todos os arquivos do sistema, se o nome não estiver na lista dele }
function MatchFamily(const AFamily: String; ABold, AItalic, AAll: Boolean): TSkiaTypeface;
const
  Weights: array[Boolean] of Integer = (400, 700);
var
  I, Distance, Best, Chosen: Integer;
  Name: String;
begin
  Result := nil;
  Name := UTF8Encode(Lower(UTF8Decode(AFamily)));
  if Name = '' then
    Exit;
  ReadFamily(Name);
  Name := #10 + Name + #10;
  repeat
    Best := MaxInt;
    Chosen := -1;
    for I := 0 to High(Entries) do
      if not Entries[I].Bad and (Pos(Name, Entries[I].Names) > 0) then
      begin
        Distance := Abs(Entries[I].Weight - Weights[ABold]) + Ord(Entries[I].Italic <> AItalic) * 10000;
        if Distance < Best then
        begin
          Best := Distance;
          Chosen := I;
        end;
      end;
    if Chosen >= 0 then
      Result := Open(Chosen);
  until (Result <> nil) or (Chosen < 0);
  if (Result = nil) and AAll and not Scanned then
  begin
    Scan;
    Result := MatchFamily(AFamily, ABold, AItalic, False);
  end;
end;

function SkiaMatchFamily(const AFamily: String; ABold, AItalic: Boolean): TSkiaTypeface;
begin
  Result := MatchFamily(AFamily, ABold, AItalic, True);
end;

const
  Usual: array[0..6] of String = ('Segoe UI', 'Roboto', 'DejaVu Sans', 'Noto Sans', 'Liberation Sans',
    'Ubuntu', 'Arial');
  // As que têm letras de outras línguas, emojis e sinais
  Spare: array[0..14] of String = ('Segoe UI Symbol', 'Segoe UI', 'Arial', 'Yu Gothic UI', 'Microsoft YaHei',
    'Yu Gothic',
    'Malgun Gothic', 'Nirmala UI', 'Leelawadee UI', 'Ebrima', 'Gadugi', 'DejaVu Sans', 'Noto Sans',
    'Noto Sans Symbols', 'Droid Sans Fallback');

function SkiaDefaultTypeface(ABold, AItalic: Boolean): TSkiaTypeface;
var
  Name: String;
  I: Integer;
begin
  for Name in Usual do
  begin
    Result := MatchFamily(Name, ABold, AItalic, False);
    if Result <> nil then
      Exit;
  end;
  Scan;
  for I := 0 to High(Entries) do
  begin
    Result := Open(I);
    if (Result <> nil) and (Result.GlyphOf(Ord('a')) <> 0) then
      Exit;
  end;
  Result := nil;
end;

function SkiaMatchCharacter(ACharacter: Cardinal; ABold, AItalic: Boolean): TSkiaTypeface;

  function Has(AFace: TSkiaTypeface): Boolean;
  begin
    Result := (AFace <> nil) and (AFace.GlyphOf(ACharacter) <> 0);
  end;

var
  Name: String;
  I: Integer;
  Opened: Boolean;
begin
  if ACharacter >= $1F000 then
  begin
    Result := MatchFamily('Segoe UI Emoji', ABold, AItalic, False);
    if Has(Result) then
      Exit;
  end;
  for Name in Spare do
  begin
    Result := MatchFamily(Name, ABold, AItalic, False);
    if Has(Result) then
      Exit;
  end;
  // Por último, uma por uma, sem guardar na memória as que não servem
  Scan;
  for I := 0 to High(Entries) do
  begin
    Opened := Entries[I].Face <> nil;
    Result := Open(I);
    if Has(Result) then
      Exit;
    if not Opened then
      FreeAndNil(Entries[I].Face);
  end;
  Result := nil;
end;

var
  I: Integer;

finalization
  for I := 0 to High(Entries) do
    Entries[I].Face.Free;

end.
