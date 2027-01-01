unit PasCraftHostPalette;

{$mode objfpc}{$H+}

{
  Model: os componentes instalados.

  Pergunta às próprias units quais componentes elas têm e em que página da paleta ficam,
  como o Lazarus faz. Um pacote novo só precisa ser incluído na compilação deste processo.
}

interface

uses
  Classes, SysUtils, Controls, fpjson;

procedure RegisterInstalledComponents;
function PaletteToJSON: TJSONArray;
{ O que os pacotes não conseguiram registrar }
function PackageErrorsToJSON: TJSONArray;

implementation

uses
  LazarusPackageIntf, ActnList, DB, RegisterLCL, PasCraftHostForeign, PasCraftHostPackages;

type
  // A LCL só aceita um método aqui
  TUnitCaller = class
    class procedure CallRegister(const AUnit: String; ARegister: TRegisterProc);
  end;

var
  Palette: TJSONArray;
  PackageErrors: TJSONArray;

procedure AddComponents(const APage: String; AClasses: array of TComponentClass);
var
  I: Integer;
begin
  for I := Low(AClasses) to High(AClasses) do
  begin
    Classes.RegisterClass(AClasses[I]);
    // Um frame precisa antes ser criado no projeto
    if AClasses[I].ClassName <> 'TFrame' then
      Palette.Add(TJSONObject.Create(['page', APage, 'class', AClasses[I].ClassName,
        'visual', AClasses[I].InheritsFrom(TControl),
        'foreign', AClasses[I].GetInterfaceEntry(IPasCraftDesigned) <> nil]));
  end;
end;

procedure AddHidden(AClasses: array of TComponentClass);
var
  I: Integer;
begin
  for I := Low(AClasses) to High(AClasses) do
    Classes.RegisterClass(AClasses[I]);
end;

procedure AddActions(const ACategory: String; const AClasses: array of TBasicActionClass;
  AResource: TComponentClass);
var
  I: Integer;
begin
  for I := Low(AClasses) to High(AClasses) do
    Classes.RegisterClass(AClasses[I]);
end;

class procedure TUnitCaller.CallRegister(const AUnit: String; ARegister: TRegisterProc);
begin
  ARegister();
end;

{ Muitos pacotes também acrescentam menus e janelas ao Lazarus, que aqui não existem: a falha
  de uma unit não pode impedir as outras }
procedure CallPackage(const APackage, AUnit: String; ARegister: TProcedure);
begin
  try
    ARegister();
  except
    on E: Exception do
      PackageErrors.Add(APackage + ', ' + AUnit + ': ' + E.Message);
  end;
end;

procedure RegisterInstalledComponents;
var
  Kind: TFieldType;
begin
  RegisterComponentsProc := @AddComponents;
  RegisterNoIconProc := @AddHidden;
  RegisterActionsProc := @AddActions;
  RegisterUnitProc := @TUnitCaller.CallRegister;
  RegisterLCL.Register;
  // No Lazarus, quem registra este é o pacote da FCL
  RegisterComponents('Data Access', [TDataSource]);
  // Os campos de uma tabela também são componentes do formulário
  for Kind := Low(TFieldType) to High(TFieldType) do
    if DefaultFieldClasses[Kind] <> nil then
      Classes.RegisterClass(DefaultFieldClasses[Kind]);
  RegisterPackages(@CallPackage);
end;

function PaletteToJSON: TJSONArray;
begin
  Result := TJSONArray(Palette.Clone);
end;

function PackageErrorsToJSON: TJSONArray;
begin
  Result := TJSONArray(PackageErrors.Clone);
end;

initialization
  Palette := TJSONArray.Create;
  PackageErrors := TJSONArray.Create;

finalization
  Palette.Free;
  PackageErrors.Free;

end.
