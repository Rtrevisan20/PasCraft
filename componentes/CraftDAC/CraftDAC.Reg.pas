unit CraftDAC.Reg;

{$mode objfpc}{$H+}

{ Registra os componentes na paleta. }

interface

procedure Register;

implementation

uses
  Classes, CraftDAC.DataSource, CraftDAC.DB, CraftDAC.MemTable, CraftDAC.Monitor, CraftDAC.Script, CraftDAC.Table;

procedure Register;
begin
  RegisterComponents('CraftDAC', [TCDConnection, TCDQuery, TCDTable, TCDMemTable, TCDDataSource,
    TCDScript, TCDMonitor]);
end;

end.
