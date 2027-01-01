unit LMX.Reg;

{$mode objfpc}{$H+}

{ Põe os controles do LMX na paleta do PasCraft }

interface

procedure Register;

implementation

uses
  Classes, LMX.DBGrids, LMX.ExtCtrls, LMX.Forms, LMX.StdCtrls;

procedure Register;
begin
  // O designer mostra um TForm, e só as propriedades que o TLMXForm também tem
  RegisterClass(TLMXForm);
  RegisterComponents('LMX', [TLMXPanel, TLMXLabel, TLMXEdit, TLMXButton, TLMXDBGrid]);
end;

end.
