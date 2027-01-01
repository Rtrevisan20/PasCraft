unit PasCraftUIStyle;

{$mode objfpc}{$H+}

{
  Model: a aparência de um componente.

  TPcLook é o que se edita no Inspetor. TPcPaintLook é a mesma coisa pronta para desenhar,
  e sabe ficar entre duas aparências, para as animações.
}

interface

uses
  Classes, Graphics;

type
  TPcDirection = (pdVertical, pdHorizontal);

  TPcPaintLook = record
    Color, ColorTo, BorderColor, TextColor: TColor;
    BorderWidth, Opacity: Single;
  end;

  { TPcLook }

  TPcLook = class(TPersistent)
  private
    FColor, FColorTo, FBorderColor, FTextColor: TColor;
    FBorderWidth: Integer;
    FOpacity: Byte;
    FOnChange: TNotifyEvent;
    procedure SetColor(AValue: TColor);
    procedure SetColorTo(AValue: TColor);
    procedure SetBorderColor(AValue: TColor);
    procedure SetTextColor(AValue: TColor);
    procedure SetBorderWidth(AValue: Integer);
    procedure SetOpacity(AValue: Byte);
    procedure Changed;
  public
    constructor Create(AOnChange: TNotifyEvent; AColor, AColorTo, ABorder, AText: TColor);
    procedure Assign(ASource: TPersistent); override;
    procedure Scale(AFactor: Double);
    function ToPaint: TPcPaintLook;
  published
    property Color: TColor read FColor write SetColor;
    // Igual a Color: sem degradê
    property ColorTo: TColor read FColorTo write SetColorTo;
    property BorderColor: TColor read FBorderColor write SetBorderColor;
    property BorderWidth: Integer read FBorderWidth write SetBorderWidth;
    property TextColor: TColor read FTextColor write SetTextColor;
    // 0 é invisível e 255 é opaco
    property Opacity: Byte read FOpacity write SetOpacity;
  end;

  { TPcShadow }

  TPcShadow = class(TPersistent)
  private
    FColor: TColor;
    FBlur, FOffsetX, FOffsetY: Integer;
    FOpacity: Byte;
    FOnChange: TNotifyEvent;
    procedure SetColor(AValue: TColor);
    procedure SetBlur(AValue: Integer);
    procedure SetOffsetX(AValue: Integer);
    procedure SetOffsetY(AValue: Integer);
    procedure SetOpacity(AValue: Byte);
    procedure Changed;
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
    procedure Scale(AFactor: Double);
    // O espaço que a sombra ocupa em volta do componente
    function Margins: TRect;
  published
    property Color: TColor read FColor write SetColor;
    property Blur: Integer read FBlur write SetBlur;
    property OffsetX: Integer read FOffsetX write SetOffsetX;
    property OffsetY: Integer read FOffsetY write SetOffsetY;
    // 0: sem sombra
    property Opacity: Byte read FOpacity write SetOpacity;
  end;

function MixColors(A, B: TColor; AAmount: Single): TColor;
function MixLooks(const A, B: TPcPaintLook; AAmount: Single): TPcPaintLook;

implementation

uses
  Math;

function MixColors(A, B: TColor; AAmount: Single): TColor;

  function Part(X, Y: Byte): Byte;
  begin
    Result := Round(X + (Integer(Y) - X) * AAmount);
  end;

begin
  A := ColorToRGB(A);
  B := ColorToRGB(B);
  Result := RGBToColor(Part(Red(A), Red(B)), Part(Green(A), Green(B)), Part(Blue(A), Blue(B)));
end;

function MixLooks(const A, B: TPcPaintLook; AAmount: Single): TPcPaintLook;
begin
  Result.Color := MixColors(A.Color, B.Color, AAmount);
  Result.ColorTo := MixColors(A.ColorTo, B.ColorTo, AAmount);
  Result.BorderColor := MixColors(A.BorderColor, B.BorderColor, AAmount);
  Result.TextColor := MixColors(A.TextColor, B.TextColor, AAmount);
  Result.BorderWidth := A.BorderWidth + (B.BorderWidth - A.BorderWidth) * AAmount;
  Result.Opacity := A.Opacity + (B.Opacity - A.Opacity) * AAmount;
end;

{ TPcLook }

constructor TPcLook.Create(AOnChange: TNotifyEvent; AColor, AColorTo, ABorder, AText: TColor);
begin
  inherited Create;
  FColor := AColor;
  FColorTo := AColorTo;
  FBorderColor := ABorder;
  FTextColor := AText;
  FBorderWidth := 1;
  FOpacity := 255;
  FOnChange := AOnChange;
end;

procedure TPcLook.Changed;
begin
  if Assigned(FOnChange) then
    FOnChange(Self);
end;

procedure TPcLook.Assign(ASource: TPersistent);
var
  Other: TPcLook;
begin
  if not (ASource is TPcLook) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  Other := TPcLook(ASource);
  FColor := Other.FColor;
  FColorTo := Other.FColorTo;
  FBorderColor := Other.FBorderColor;
  FTextColor := Other.FTextColor;
  FBorderWidth := Other.FBorderWidth;
  FOpacity := Other.FOpacity;
  Changed;
end;

procedure TPcLook.Scale(AFactor: Double);
begin
  BorderWidth := Round(FBorderWidth * AFactor);
end;

function TPcLook.ToPaint: TPcPaintLook;
begin
  Result.Color := ColorToRGB(FColor);
  Result.ColorTo := ColorToRGB(FColorTo);
  Result.BorderColor := ColorToRGB(FBorderColor);
  Result.TextColor := ColorToRGB(FTextColor);
  Result.BorderWidth := FBorderWidth;
  Result.Opacity := FOpacity / 255;
end;

procedure TPcLook.SetColor(AValue: TColor);
begin
  if FColor = AValue then
    Exit;
  FColor := AValue;
  Changed;
end;

procedure TPcLook.SetColorTo(AValue: TColor);
begin
  if FColorTo = AValue then
    Exit;
  FColorTo := AValue;
  Changed;
end;

procedure TPcLook.SetBorderColor(AValue: TColor);
begin
  if FBorderColor = AValue then
    Exit;
  FBorderColor := AValue;
  Changed;
end;

procedure TPcLook.SetTextColor(AValue: TColor);
begin
  if FTextColor = AValue then
    Exit;
  FTextColor := AValue;
  Changed;
end;

procedure TPcLook.SetBorderWidth(AValue: Integer);
begin
  AValue := Max(AValue, 0);
  if FBorderWidth = AValue then
    Exit;
  FBorderWidth := AValue;
  Changed;
end;

procedure TPcLook.SetOpacity(AValue: Byte);
begin
  if FOpacity = AValue then
    Exit;
  FOpacity := AValue;
  Changed;
end;

{ TPcShadow }

constructor TPcShadow.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FColor := clBlack;
  FBlur := 6;
  FOffsetY := 2;
  FOnChange := AOnChange;
end;

procedure TPcShadow.Changed;
begin
  if Assigned(FOnChange) then
    FOnChange(Self);
end;

procedure TPcShadow.Assign(ASource: TPersistent);
var
  Other: TPcShadow;
begin
  if not (ASource is TPcShadow) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  Other := TPcShadow(ASource);
  FColor := Other.FColor;
  FBlur := Other.FBlur;
  FOffsetX := Other.FOffsetX;
  FOffsetY := Other.FOffsetY;
  FOpacity := Other.FOpacity;
  Changed;
end;

procedure TPcShadow.Scale(AFactor: Double);
begin
  Blur := Round(FBlur * AFactor);
  OffsetX := Round(FOffsetX * AFactor);
  OffsetY := Round(FOffsetY * AFactor);
end;

function TPcShadow.Margins: TRect;
begin
  Result := Rect(0, 0, 0, 0);
  if FOpacity = 0 then
    Exit;
  Result.Left := Max(FBlur - FOffsetX, 0);
  Result.Top := Max(FBlur - FOffsetY, 0);
  Result.Right := Max(FBlur + FOffsetX, 0);
  Result.Bottom := Max(FBlur + FOffsetY, 0);
end;

procedure TPcShadow.SetColor(AValue: TColor);
begin
  if FColor = AValue then
    Exit;
  FColor := AValue;
  Changed;
end;

procedure TPcShadow.SetBlur(AValue: Integer);
begin
  AValue := EnsureRange(AValue, 0, 100);
  if FBlur = AValue then
    Exit;
  FBlur := AValue;
  Changed;
end;

procedure TPcShadow.SetOffsetX(AValue: Integer);
begin
  if FOffsetX = AValue then
    Exit;
  FOffsetX := AValue;
  Changed;
end;

procedure TPcShadow.SetOffsetY(AValue: Integer);
begin
  if FOffsetY = AValue then
    Exit;
  FOffsetY := AValue;
  Changed;
end;

procedure TPcShadow.SetOpacity(AValue: Byte);
begin
  if FOpacity = AValue then
    Exit;
  FOpacity := AValue;
  Changed;
end;

end.
