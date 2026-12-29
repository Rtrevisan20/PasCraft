# Plugins do PasCraft

Um plugin é um programa à parte que conversa com a IDE. Se ele travar ou fechar, a IDE continua
funcionando. Pode ser escrito em qualquer linguagem; em Pascal, a própria IDE o compila.

## Um plugin em Pascal

O caminho mais curto é **Arquivo > Novo projeto > Plugin da IDE**: o PasCraft cria tudo o que está
abaixo, e F9 compila e instala.

Para fazer à mão, crie uma pasta com dois arquivos. `plugin.json`:

```json
{
  "name": "Maiúsculas",
  "description": "Passa a seleção para maiúsculas.",
  "program": "maiusculas.lpr"
}
```

`maiusculas.lpr`:

```pascal
program maiusculas;

{$mode objfpc}{$H+}

uses
  SysUtils, PasCraftPlugin;

procedure Upper(const AContext: TPasCraftContext);
begin
  ReplaceSelection(UTF8Encode(UnicodeUpperCase(UTF8Decode(AContext.Selection))));
end;

begin
  AddCommand('Passar para maiúsculas', @Upper);
  RunPlugin;
end.
```

No PasCraft, clique em **Pacotes**, aba **Plugins**, **Instalar plugin...** e escolha o
`plugin.json`. O comando aparece no menu **Plugins** da barra. Depois de mudar o código, clique em
**Reiniciar**.

A unit `PasCraftPlugin` vem com a IDE; veja nela tudo o que um plugin pode fazer. A pasta
`organizar` é um exemplo completo.

## Outras linguagens

Em `program`, indique o executável. Cada mensagem é uma linha em JSON, em UTF-8: a IDE escreve na
entrada padrão do plugin e lê a saída padrão. Uma linha que não seja um pedido válido encerra o
plugin.

Da IDE para o plugin:

| `event` | Outros campos |
|---|---|
| `start` | `api` (hoje, 1), `project` (o `.lpi`, ou `null`) |
| `menu` | `id`, `file`, `text`, `selection`, `line`, `column` |
| `project` | `file`: um projeto foi aberto |
| `saved` | `file` |
| `built` | `success` |

Do plugin para a IDE:

| `cmd` | Outros campos |
|---|---|
| `menu` | `items`: lista de `{"id", "title"}` |
| `replace` | `text`; com `"selection": true`, troca só a seleção ou, sem uma, escreve no cursor |
| `status` | `text` |
| `message` | `text`; opcionais: `severity` (`info`, `warning`, `error`), `file`, `line`, `column` |
| `open` | `file`; opcionais: `line`, `column` |
| `save`, `compile`, `run` | |

`replace` vale uma vez por comando do menu, e só se a pessoa não mudou o código nesse meio-tempo.

## Segurança

Um plugin roda com as mesmas permissões que você. Instale só os de quem você confia.

Os arquivos desta pasta estão sob a licença MIT: um plugin pode ter a licença que o autor quiser.
