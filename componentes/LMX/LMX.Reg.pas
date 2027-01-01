unit LMX.Reg;

{$mode objfpc}{$H+}

{ Põe os controles do LMX na paleta do PasCraft, cada um na página em que a LCL tem o equivalente. }

interface

procedure Register;

implementation

uses
  Classes, LMX.DBGrids, LMX.ExtCtrls, LMX.Forms, LMX.StdCtrls;

procedure Register;
begin
  // O designer mostra um TForm, e só as propriedades que o TLMXForm também tem
  RegisterClass(TLMXForm);
  RegisterComponents('Standard', [TLMXButton, TLMXLabel, TLMXEdit, TLMXPanel]);
  RegisterComponents('Data Controls', [TLMXDBGrid]);
end;

end.
