unit LmxReg;

{$mode objfpc}{$H+}

{ Põe os controles do LMX na paleta do PasCraft }

interface

procedure Register;

implementation

uses
  Classes, LmxControls, LmxCanvasSkia;

procedure Register;
begin
  RegisterComponents('LMX', [TLmxPanel, TLmxLabel, TLmxEdit, TLmxButton]);
end;

end.
