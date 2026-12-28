# Imagens do PasCraft

O símbolo é o Triângulo de Pascal: cada bloco azul vale 1 e o dourado é o 2.

| Pasta | O que há |
|---|---|
| `logo` | Símbolo e logo com o nome, para fundo escuro e claro |
| `icone` | Ícone do programa: `.ico`, `.svg` e PNG de 16 a 1024. Até 32 px ele perde o fundo, para continuar nítido |
| `arquivos` | Ícones de projeto (`.lpi`), unit (`.pas`) e formulário (`.lfm`) |
| `barra` | Botões da barra de ferramentas |
| `componentes` | Um ícone para cada componente da LCL. `componentes.png` mostra todos |
| `conceitos` | As outras ideias de logo |

Os arquivos `.vectorcraft` são os originais, para abrir e editar no VectorCraft. Os de `logo`,
`icone`, `arquivos` e `conceitos` foram desenhados lá. Os de `barra` e o `componentes.vectorcraft`,
que reúne todos os componentes, vêm dos desenhos em `src/view/pascraft_icons.rs`: para mudar o que
a IDE mostra, mude esse arquivo e grave os SVG de novo com
`cargo run --example pascraft_export_icons`.
