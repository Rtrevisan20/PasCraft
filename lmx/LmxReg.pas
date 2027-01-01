unit LmxReg;

{$mode objfpc}{$H+}

{ Põe os controles do LMX na paleta do PasCraft }

interface

procedure Register;

implementation

uses
  Classes, LmxControls, LmxDBGrid, LmxForms;

procedure Register;
begin
  // O designer mostra um TForm, e só as propriedades que o TLmxForm também tem
  RegisterClass(TLmxForm);
  RegisterComponents('LMX', [TLmxPanel, TLmxLabel, TLmxEdit, TLmxButton, TLmxDBGrid]);
end;

end.
