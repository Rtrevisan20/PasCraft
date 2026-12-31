unit CraftDAC.Reg;

{$mode objfpc}{$H+}

{ Registra os componentes na paleta. }

interface

procedure Register;

implementation

uses
  Classes, CraftDAC.DB, CraftDAC.MemTable, CraftDAC.Monitor, CraftDAC.Script, CraftDAC.Table;

procedure Register;
begin
  RegisterComponents('CraftDAC', [TCDConnection, TCDQuery, TCDTable, TCDMemTable, TCDScript,
    TCDMonitor]);
end;

end.
