program LmxDemo;

{$mode objfpc}{$H+}
{$apptype gui}
{$R LmxDemo.rc}

{ A janela do protótipo: sem LCL }

uses
  LmxCanvasSkia, LmxWindow, LmxDemoForm;

var
  Form: TDemoForm;

begin
  Form := TDemoForm.Create(nil);
  try
    Form.Show;
    LmxRun;
  finally
    Form.Free;
  end;
end.
