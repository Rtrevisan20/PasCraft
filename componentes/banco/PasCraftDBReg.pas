unit PasCraftDBReg;

{$mode objfpc}{$H+}

{ Registra os componentes na paleta. }

interface

procedure Register;

implementation

uses
  Classes, PasCraftDB, PasCraftMemTable;

procedure Register;
begin
  RegisterComponents('PasCraft Banco', [TPcConnection, TPcQuery, TPcMemTable]);
end;

end.
