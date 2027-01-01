unit PasCraftHostForeign;

{$mode objfpc}{$H+}

{
  Controles que não são da LCL, como os do LMX.

  O pacote deles declara esta mesma interface, com o mesmo GUID, e a implementa: assim o
  designer não depende do pacote, nem o pacote do designer.
}

interface

uses
  Classes;

type
  IPasCraftDesigned = interface
    ['{7E2A9D34-51C6-4B0F-8D1B-6A3F0C5E7B12}']
    // Relativo ao pai
    procedure GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
    procedure SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
    // nil: está solto no formulário
    function DesignParent: TComponent;
    // False: não aceita este componente dentro dele
    function AddDesignChild(AChild: TComponent): Boolean;
    function AcceptsDesignChildren: Boolean;
    // Sai de dentro do pai e fica solto no formulário
    procedure LeaveDesignParent;
    // Põe no lugar este e os outros soltos no formulário, que tem este tamanho por dentro
    procedure DesignArrange(AWidth, AHeight: Integer);
    // A ordem entre os irmãos, e quantos eles são. O último fica na frente
    function DesignIndex: Integer;
    function DesignSiblings: Integer;
    procedure SetDesignIndex(AIndex: Integer);
    // Desenha a si e aos filhos. ABits: BGRA, de cima para baixo. AFont: a do formulário
    procedure DesignPaint(ABits: Pointer; AWidth, AHeight: Integer; AFont: TPersistent);
  end;

function Designed(AComponent: TComponent; out AControl: IPasCraftDesigned): Boolean;
{ O canto do controle no formulário }
procedure DesignOrigin(AControl: IPasCraftDesigned; out X, Y: Integer);
{ Segue o Align e os Anchors dos controles soltos em AForm }
procedure ArrangeDesigned(AForm: TComponent; AWidth, AHeight: Integer);
{ Desenha os controles soltos de AForm por cima da imagem dele }
procedure PaintDesigned(AForm: TComponent; ABits: Pointer; AWidth, AHeight: Integer);

implementation

uses
  SysUtils, TypInfo;

function Designed(AComponent: TComponent; out AControl: IPasCraftDesigned): Boolean;
begin
  AControl := nil;
  Result := (AComponent <> nil) and Supports(AComponent, IPasCraftDesigned, AControl);
end;

procedure DesignOrigin(AControl: IPasCraftDesigned; out X, Y: Integer);
var
  Left, Top, Width, Height: Integer;
  Parent: TComponent;
begin
  X := 0;
  Y := 0;
  repeat
    AControl.GetDesignBounds(Left, Top, Width, Height);
    Inc(X, Left);
    Inc(Y, Top);
    // À parte: Designed limpa AControl antes de olhar o pai
    Parent := AControl.DesignParent;
  until not Designed(Parent, AControl);
end;

procedure ArrangeDesigned(AForm: TComponent; AWidth, AHeight: Integer);
var
  I: Integer;
  Control: IPasCraftDesigned;
begin
  for I := 0 to AForm.ComponentCount - 1 do
    if Designed(AForm.Components[I], Control) and (Control.DesignParent = nil) then
    begin
      // Um cuida de todos
      Control.DesignArrange(AWidth, AHeight);
      Exit;
    end;
end;

procedure PaintDesigned(AForm: TComponent; ABits: Pointer; AWidth, AHeight: Integer);
var
  I: Integer;
  Control: IPasCraftDesigned;
  Font: TPersistent;
begin
  Font := nil;
  if IsPublishedProp(AForm, 'Font') then
    Font := TPersistent(GetObjectProp(AForm, 'Font'));
  for I := 0 to AForm.ComponentCount - 1 do
    if Designed(AForm.Components[I], Control) and (Control.DesignParent = nil) then
      Control.DesignPaint(ABits, AWidth, AHeight, Font);
end;

end.
