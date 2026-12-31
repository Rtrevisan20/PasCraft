unit PasCraftDBReg;

{$mode objfpc}{$H+}

{ Registra os componentes na paleta. }

interface

procedure Register;

implementation

uses
  Classes, PasCraftDB;

procedure Register;
begin
  RegisterComponents('PasCraft Banco', [TPcConnection, TPcQuery]);
end;

end.
