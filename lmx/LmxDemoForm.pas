unit LmxDemoForm;

{$mode objfpc}{$H+}

interface

uses
  Classes, LmxControls, LmxForms;

type
  TDemoForm = class(TLmxForm)
    PanelCard: TLmxPanel;
    LabelName: TLmxLabel;
    EditName: TLmxEdit;
    ButtonOk: TLmxButton;
    LabelResult: TLmxLabel;
    procedure ButtonOkClick(ASender: TObject);
  end;

implementation

{$R *.lfm}

procedure TDemoForm.ButtonOkClick(ASender: TObject);
begin
  LabelResult.Caption := 'Olá, ' + EditName.Text + '!';
end;

end.
