unit CraftDAC.DataSource;

{$mode objfpc}{$H+}

interface

uses
  DB;

type
  /// <summary>Liga uma consulta ou tabela aos controles que a mostram, como uma grade: escolha-a em
  /// DataSet, e este componente no DataSource do controle. É um TDataSource, e serve onde ele serve, da
  /// LCL ou do LMX.</summary>
  TCDDataSource = class(TDataSource)
  end;

implementation

end.
