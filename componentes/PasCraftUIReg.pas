unit PasCraftUIReg;

{$mode objfpc}{$H+}

{ Põe os componentes na paleta do PasCraft e do Lazarus }

interface

procedure Register;

implementation

uses
  Classes, PasCraftUIControls;

procedure Register;
begin
  RegisterComponents('PasCraft', [TPcButton, TPcPanel]);
end;

end.
