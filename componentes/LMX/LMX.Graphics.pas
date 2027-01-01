unit LMX.Graphics;

{$mode objfpc}{$H+}

{
  As cores e a fonte das propriedades dos controles, com os nomes e os valores da Graphics da
  LCL. Nas units de desenho, a cor é TLMXColor, que tem também a transparência.
}

interface

uses
  Classes, SysUtils, LMX.Canvas;

type
  // $00BBGGRR, como na LCL
  TColor = -$7FFFFFFF - 1..$7FFFFFFF;

  TFontStyle = (fsBold, fsItalic, fsUnderline, fsStrikeOut);
  TFontStyles = set of TFontStyle;

const
  clBlack = TColor($000000);
  clMaroon = TColor($000080);
  clGreen = TColor($008000);
  clOlive = TColor($008080);
  clNavy = TColor($800000);
  clPurple = TColor($800080);
  clTeal = TColor($808000);
  clGray = TColor($808080);
  clSilver = TColor($C0C0C0);
  clRed = TColor($0000FF);
  clLime = TColor($00FF00);
  clYellow = TColor($00FFFF);
  clBlue = TColor($FF0000);
  clFuchsia = TColor($FF00FF);
  clAqua = TColor($FFFF00);
  clLtGray = TColor($C0C0C0);
  clDkGray = TColor($808080);
  clWhite = TColor($FFFFFF);
  clMoneyGreen = TColor($C0DCC0);
  clSkyBlue = TColor($F0CAA6);
  clCream = TColor($F0FBFF);
  clMedGray = TColor($A4A0A0);
  // Não desenha o fundo
  clNone = TColor($1FFFFFFF);
  // A cor de sempre do controle
  clDefault = TColor($20000000);
  // As do Windows
  clScrollBar = TColor($80000000 or 0);
  clBackground = TColor($80000000 or 1);
  clActiveCaption = TColor($80000000 or 2);
  clInactiveCaption = TColor($80000000 or 3);
  clMenu = TColor($80000000 or 4);
  clWindow = TColor($80000000 or 5);
  clWindowFrame = TColor($80000000 or 6);
  clMenuText = TColor($80000000 or 7);
  clWindowText = TColor($80000000 or 8);
  clCaptionText = TColor($80000000 or 9);
  clActiveBorder = TColor($80000000 or 10);
  clInactiveBorder = TColor($80000000 or 11);
  clAppWorkspace = TColor($80000000 or 12);
  clHighlight = TColor($80000000 or 13);
  clHighlightText = TColor($80000000 or 14);
  clBtnFace = TColor($80000000 or 15);
  clBtnShadow = TColor($80000000 or 16);
  clGrayText = TColor($80000000 or 17);
  clBtnText = TColor($80000000 or 18);
  clInactiveCaptionText = TColor($80000000 or 19);
  clBtnHighlight = TColor($80000000 or 20);
  cl3DDkShadow = TColor($80000000 or 21);
  cl3DLight = TColor($80000000 or 22);
  clInfoText = TColor($80000000 or 23);
  clInfoBk = TColor($80000000 or 24);
  clHotLight = TColor($80000000 or 26);
  clGradientActiveCaption = TColor($80000000 or 27);
  clGradientInactiveCaption = TColor($80000000 or 28);
  clMenuHighlight = TColor($80000000 or 29);
  clMenuBar = TColor($80000000 or 30);
  clForm = TColor($80000000 or 31);
  clColorDesktop = TColor($80000000 or 1);
  cl3DFace = TColor($80000000 or 15);
  cl3DShadow = TColor($80000000 or 16);
  cl3DHiLight = TColor($80000000 or 20);
  clBtnHiLight = TColor($80000000 or 20);

type
  TLMXFontBase = function: TLMXFontData of object;

  { TLMXFont }

  /// <summary>A fonte de um controle. O que não foi escolhido (Name em "default", Size em 0, Color em
  /// clDefault) vem do pai.</summary>
  TLMXFont = class(TPersistent)
  private
    FName: String;
    FHeight: Integer;
    FColor: TColor;
    FStyle, FUsualStyle: TFontStyles;
    FOnChange: TNotifyEvent;
    FBase: TLMXFontBase;
    function GetSize: Integer;
    procedure SetSize(AValue: Integer);
    procedure SetName(const AValue: String);
    procedure SetHeight(AValue: Integer);
    procedure SetColor(AValue: TColor);
    procedure SetStyle(AValue: TFontStyles);
    function IsNameStored: Boolean;
    function IsStyleStored: Boolean;
    procedure Changed;
  public
    // AStyle: o estilo de quem não escolheu outro
    // ABase: a fonte que vale para o que não foi escolhido
    constructor Create(AOnChange: TNotifyEvent; ABase: TLMXFontBase = nil; AStyle: TFontStyles = []);
    // ASource pode ser também o TFont da LCL
    procedure Assign(ASource: TPersistent); override;
    // Volta a não ter nada escolhido, sem avisar
    procedure Reset;
    // Muda o estilo sem avisar
    procedure TakeStyle(AValue: TFontStyles);
    // ABase com o que foi escolhido aqui
    function Over(const ABase: TLMXFontData): TLMXFontData;
  published
    property Color: TColor read FColor write SetColor default clDefault;
    /// <summary>O tamanho em pixels, negativo como na LCL.</summary>
    property Height: Integer read FHeight write SetHeight default 0;
    property Name: String read FName write SetName stored IsNameStored;
    /// <summary>O tamanho em pontos. Sem um escolhido, mostra o do pai. Zero volta para o dele.</summary>
    property Size: Integer read GetSize write SetSize stored False;
    property Style: TFontStyles read FStyle write SetStyle stored IsStyleStored;
  end;

function RGBToColor(ARed, AGreen, ABlue: Byte): TColor;
{ A cor do Windows, como clBtnFace, em $00BBGGRR }
function ColorToRGB(AColor: TColor): TColor;
{ A cor para desenhar. ADefault é a de clDefault }
function LMXColor(AColor: TColor; ADefault: TLMXColor): TLMXColor;
{ AColor com um tanto de AOther, de 0 a 1 }
function LMXMix(AColor, AOther: TLMXColor; AAmount: Single): TLMXColor;
function LMXStyles(const AFont: TLMXFontData): TFontStyles;
// Falso: não há uma cor com este nome
function IdentToColor(const AIdent: String; var AValue: LongInt): Boolean;

implementation

uses
  {$ifdef WINDOWS}Windows, {$endif}TypInfo;

const
  DefaultName = 'default';
  // Só a LCL tem esta: é a cor de um formulário
  FormColor = 31;

  Names: array[0..59] of TIdentMapEntry = (
    (Value: clBlack; Name: 'clBlack'),
    (Value: clMaroon; Name: 'clMaroon'),
    (Value: clGreen; Name: 'clGreen'),
    (Value: clOlive; Name: 'clOlive'),
    (Value: clNavy; Name: 'clNavy'),
    (Value: clPurple; Name: 'clPurple'),
    (Value: clTeal; Name: 'clTeal'),
    (Value: clGray; Name: 'clGray'),
    (Value: clSilver; Name: 'clSilver'),
    (Value: clRed; Name: 'clRed'),
    (Value: clLime; Name: 'clLime'),
    (Value: clYellow; Name: 'clYellow'),
    (Value: clBlue; Name: 'clBlue'),
    (Value: clFuchsia; Name: 'clFuchsia'),
    (Value: clAqua; Name: 'clAqua'),
    (Value: clLtGray; Name: 'clLtGray'),
    (Value: clDkGray; Name: 'clDkGray'),
    (Value: clWhite; Name: 'clWhite'),
    (Value: clMoneyGreen; Name: 'clMoneyGreen'),
    (Value: clSkyBlue; Name: 'clSkyBlue'),
    (Value: clCream; Name: 'clCream'),
    (Value: clMedGray; Name: 'clMedGray'),
    (Value: clNone; Name: 'clNone'),
    (Value: clDefault; Name: 'clDefault'),
    (Value: clScrollBar; Name: 'clScrollBar'),
    (Value: clBackground; Name: 'clBackground'),
    (Value: clActiveCaption; Name: 'clActiveCaption'),
    (Value: clInactiveCaption; Name: 'clInactiveCaption'),
    (Value: clMenu; Name: 'clMenu'),
    (Value: clWindow; Name: 'clWindow'),
    (Value: clWindowFrame; Name: 'clWindowFrame'),
    (Value: clMenuText; Name: 'clMenuText'),
    (Value: clWindowText; Name: 'clWindowText'),
    (Value: clCaptionText; Name: 'clCaptionText'),
    (Value: clActiveBorder; Name: 'clActiveBorder'),
    (Value: clInactiveBorder; Name: 'clInactiveBorder'),
    (Value: clAppWorkspace; Name: 'clAppWorkspace'),
    (Value: clHighlight; Name: 'clHighlight'),
    (Value: clHighlightText; Name: 'clHighlightText'),
    (Value: clBtnFace; Name: 'clBtnFace'),
    (Value: clBtnShadow; Name: 'clBtnShadow'),
    (Value: clGrayText; Name: 'clGrayText'),
    (Value: clBtnText; Name: 'clBtnText'),
    (Value: clInactiveCaptionText; Name: 'clInactiveCaptionText'),
    (Value: clBtnHighlight; Name: 'clBtnHighlight'),
    (Value: cl3DDkShadow; Name: 'cl3DDkShadow'),
    (Value: cl3DLight; Name: 'cl3DLight'),
    (Value: clInfoText; Name: 'clInfoText'),
    (Value: clInfoBk; Name: 'clInfoBk'),
    (Value: clHotLight; Name: 'clHotLight'),
    (Value: clGradientActiveCaption; Name: 'clGradientActiveCaption'),
    (Value: clGradientInactiveCaption; Name: 'clGradientInactiveCaption'),
    (Value: clMenuHighlight; Name: 'clMenuHighlight'),
    (Value: clMenuBar; Name: 'clMenuBar'),
    (Value: clForm; Name: 'clForm'),
    (Value: clColorDesktop; Name: 'clColorDesktop'),
    (Value: cl3DFace; Name: 'cl3DFace'),
    (Value: cl3DShadow; Name: 'cl3DShadow'),
    (Value: cl3DHiLight; Name: 'cl3DHiLight'),
    (Value: clBtnHiLight; Name: 'clBtnHiLight')
  );

function ColorToIdent(AValue: LongInt; var AIdent: String): Boolean;
begin
  Result := IntToIdent(AValue, AIdent, Names);
end;

function IdentToColor(const AIdent: String; var AValue: LongInt): Boolean;
begin
  Result := IdentToInt(AIdent, AValue, Names);
end;

function RGBToColor(ARed, AGreen, ABlue: Byte): TColor;
begin
  Result := ARed or (AGreen shl 8) or (ABlue shl 16);
end;

const
  ButtonFace = 15;

{$ifndef WINDOWS}
{ As cores do sistema. Fora do Windows, são as de um Windows novo }
function GetSysColor(AIndex: Integer): TColor;
const
  Values: array[0..30] of TColor = (
    $C8C8C8, $000000, $D1B499, $DBCDBF, $F0F0F0, $FFFFFF, $646464, $000000,
    $000000, $000000, $B4B4B4, $FCF7F4, $ABABAB, $D77800, $FFFFFF, $F0F0F0,
    $A0A0A0, $6D6D6D, $000000, $000000, $FFFFFF, $696969, $E3E3E3, $000000,
    $E1FFFF, $000000, $CC6600, $EAD1B9, $F2E4D7, $FF9933, $F0F0F0);
begin
  Result := 0;
  if AIndex <= High(Values) then
    Result := Values[AIndex];
end;
{$endif}

function ColorToRGB(AColor: TColor): TColor;
var
  Index: Integer;
begin
  Result := AColor;
  if AColor >= 0 then
    Exit;
  Index := AColor and $FF;
  if Index = FormColor then
    Index := ButtonFace;
  Result := GetSysColor(Index) and $FFFFFF;
end;

function LMXColor(AColor: TColor; ADefault: TLMXColor): TLMXColor;
begin
  if AColor = clDefault then
    Exit(ADefault);
  if AColor = clNone then
    Exit(0);
  AColor := ColorToRGB(AColor);
  Result := $FF000000 or (Cardinal(AColor and $FF) shl 16) or Cardinal(AColor and $FF00)
    or (Cardinal(AColor shr 16) and $FF);
end;

function LMXMix(AColor, AOther: TLMXColor; AAmount: Single): TLMXColor;
var
  Shift, First, Second: Integer;
begin
  Result := AColor and $FF000000;
  Shift := 0;
  while Shift <= 16 do
  begin
    First := (AColor shr Shift) and $FF;
    Second := (AOther shr Shift) and $FF;
    Result := Result or (Cardinal(Round(First + (Second - First) * AAmount)) shl Shift);
    Inc(Shift, 8);
  end;
end;

function LMXStyles(const AFont: TLMXFontData): TFontStyles;
begin
  Result := [];
  if AFont.Bold then
    Include(Result, fsBold);
  if AFont.Italic then
    Include(Result, fsItalic);
  if AFont.Underline then
    Include(Result, fsUnderline);
  if AFont.StrikeOut then
    Include(Result, fsStrikeOut);
end;

{ TLMXFont }

constructor TLMXFont.Create(AOnChange: TNotifyEvent; ABase: TLMXFontBase; AStyle: TFontStyles);
begin
  inherited Create;
  FBase := ABase;
  FUsualStyle := AStyle;
  Reset;
  FOnChange := AOnChange;
end;

procedure TLMXFont.Reset;
begin
  FName := DefaultName;
  FHeight := 0;
  FColor := clDefault;
  FStyle := FUsualStyle;
end;

procedure TLMXFont.Assign(ASource: TPersistent);
var
  Styles: String;
  Item: TFontStyle;
begin
  if (ASource = nil) or not IsPublishedProp(ASource, 'Height') or not IsPublishedProp(ASource, 'Style') then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FName := GetStrProp(ASource, 'Name');
  FHeight := GetOrdProp(ASource, 'Height');
  FColor := GetOrdProp(ASource, 'Color');
  // Pelos nomes: o estilo da LCL é de outro tipo
  Styles := GetSetProp(ASource, 'Style', False);
  FStyle := [];
  for Item in TFontStyle do
    if Pos(',' + GetEnumName(TypeInfo(TFontStyle), Ord(Item)) + ',', ',' + Styles + ',') > 0 then
      Include(FStyle, Item);
  Changed;
end;

procedure TLMXFont.TakeStyle(AValue: TFontStyles);
begin
  FStyle := AValue;
end;

function TLMXFont.Over(const ABase: TLMXFontData): TLMXFontData;
begin
  Result := ABase;
  if IsNameStored then
    Result.Name := FName;
  if FHeight <> 0 then
    Result.Size := Abs(FHeight);
  Result.Bold := fsBold in FStyle;
  Result.Italic := fsItalic in FStyle;
  Result.Underline := fsUnderline in FStyle;
  Result.StrikeOut := fsStrikeOut in FStyle;
end;

procedure TLMXFont.Changed;
begin
  if Assigned(FOnChange) then
    FOnChange(Self);
end;

function TLMXFont.IsNameStored: Boolean;
begin
  Result := (FName <> '') and not SameText(FName, DefaultName);
end;

function TLMXFont.IsStyleStored: Boolean;
begin
  Result := FStyle <> FUsualStyle;
end;

function TLMXFont.GetSize: Integer;
begin
  if (FHeight = 0) and Assigned(FBase) then
    Result := Round(FBase().Size * 72 / 96)
  else
    Result := Round(-FHeight * 72 / 96);
end;

procedure TLMXFont.SetSize(AValue: Integer);
begin
  Height := Round(-AValue * 96 / 72);
end;

procedure TLMXFont.SetName(const AValue: String);
begin
  if AValue = FName then
    Exit;
  FName := AValue;
  Changed;
end;

procedure TLMXFont.SetHeight(AValue: Integer);
begin
  if AValue = FHeight then
    Exit;
  FHeight := AValue;
  Changed;
end;

procedure TLMXFont.SetColor(AValue: TColor);
begin
  if AValue = FColor then
    Exit;
  FColor := AValue;
  Changed;
end;

procedure TLMXFont.SetStyle(AValue: TFontStyles);
begin
  if AValue = FStyle then
    Exit;
  FStyle := AValue;
  Changed;
end;

initialization
  RegisterIntegerConsts(TypeInfo(TColor), @IdentToColor, @ColorToIdent);

end.
