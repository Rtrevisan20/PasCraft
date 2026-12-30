//! Model: a quebra visual das linhas. O arquivo não muda, só o desenho.

/// Largura de um tab, em letras, como o egui desenha.
const TAB: usize = 4;
/// Recuo a mais do que continua na linha de baixo.
const HANGING: usize = 2;

/// Uma parte da linha, entre duas quebras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// Em bytes.
    pub from: usize,
    pub to: usize,
    /// Recuo, em letras.
    pub indent: usize,
}

fn width(c: char) -> usize {
    if c == '\t' { TAB } else { 1 }
}

/// Divide a linha em partes de até `limit` letras. Prefere quebrar depois de um espaço.
pub fn segments(line: &str, limit: Option<usize>) -> Vec<Segment> {
    let whole = Segment { from: 0, to: line.len(), indent: 0 };
    let Some(limit) = limit.map(|l| l.max(1)) else { return vec![whole] };
    let blank: usize = line.chars().take_while(|c| c.is_whitespace()).map(width).sum();
    let hanging = (blank + HANGING).min(limit / 2);
    let start = line.len() - line.trim_start().len();

    let mut result = Vec::new();
    let mut current = whole;
    let mut column = 0;
    // Depois do último espaço desta parte, e a coluna ali
    let mut space = None;
    for (at, c) in line.char_indices() {
        // Um espaço que passa do limite fica no fim da parte, sem ocupar a próxima
        if column + width(c) > limit && !c.is_whitespace() && at > current.from {
            let (cut, before) = space.take().unwrap_or((at, column));
            result.push(Segment { to: cut, ..current });
            current = Segment { from: cut, to: line.len(), indent: hanging };
            column = hanging + (column - before);
        }
        column += width(c);
        if c.is_whitespace() && at >= start {
            space = Some((at + c.len_utf8(), column));
        }
    }
    result.push(current);
    result
}

/// A parte em que um byte aparece.
pub fn segment_of(segments: &[Segment], byte: usize) -> usize {
    segments.iter().rposition(|s| s.from <= byte).unwrap_or(0)
}

/// Em que linha da tela cada linha do arquivo começa.
#[derive(Debug, Default)]
pub struct Rows {
    limit: Option<usize>,
    /// Arquivo e versão a que `first` se refere.
    version: Option<(u64, u64)>,
    /// Vazio sem a quebra e sem nada recolhido: cada linha ocupa uma. No fim, o total.
    first: Vec<usize>,
    lines: usize,
    /// As linhas recolhidas, com a primeira e a última de cada trecho.
    hidden: Vec<(usize, usize)>,
}

impl Rows {
    pub fn limit(&self) -> Option<usize> {
        self.limit
    }

    pub fn update(
        &mut self,
        version: (u64, u64),
        lines: &[String],
        limit: Option<usize>,
        hidden: Vec<(usize, usize)>,
    ) {
        self.lines = lines.len();
        if (self.version, self.limit) == (Some(version), limit) && self.hidden == hidden {
            return;
        }
        (self.version, self.limit) = (Some(version), limit);
        self.first.clear();
        self.hidden = hidden;
        if limit.is_none() && self.hidden.is_empty() {
            return;
        }
        let columns = limit.unwrap_or(usize::MAX);
        let mut row = 0;
        for (index, line) in lines.iter().enumerate() {
            self.first.push(row);
            if self.is_hidden(index) {
                continue; // não ocupa lugar nenhum
            }
            // Quase todas as linhas cabem, e contar os bytes é barato
            let fits = limit.is_none() || line.len() <= columns && !line.contains('\t');
            row += if fits { 1 } else { segments(line, limit).len() };
        }
        self.first.push(row);
    }

    pub fn is_hidden(&self, line: usize) -> bool {
        self.hidden.iter().any(|(from, to)| (*from..=*to).contains(&line))
    }

    pub fn total(&self) -> usize {
        self.first.last().copied().unwrap_or(self.lines)
    }

    pub fn first(&self, line: usize) -> usize {
        self.first.get(line).copied().unwrap_or(line)
    }

    /// A linha do arquivo e a parte dela que estão nessa linha da tela.
    pub fn line_at(&self, row: usize) -> (usize, usize) {
        let row = row.min(self.total().saturating_sub(1));
        if self.first.is_empty() {
            return (row, 0);
        }
        let line = self.first.partition_point(|first| *first <= row) - 1;
        (line, row - self.first[line])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(line: &str, limit: usize) -> Vec<&str> {
        segments(line, Some(limit)).iter().map(|s| &line[s.from..s.to]).collect()
    }

    #[test]
    fn breaks_after_spaces() {
        assert_eq!(parts("um dois tres", 8), ["um dois ", "tres"]);
        assert_eq!(parts("um dois", 7), ["um dois"]);
        assert_eq!(parts("", 7), [""]);
        assert_eq!(parts("abcdefghij", 4), ["abcd", "ef", "gh", "ij"], "sem espaço, corta");
        assert_eq!(parts("  x := ação + coração;", 12), ["  x := ação ", "+ ", "coração;"]);
        assert_eq!(segments("    um dois tres", Some(12))[1].indent, 6);
        assert_eq!(segments("um dois", None).len(), 1);
    }

    #[test]
    fn keeps_every_byte_and_the_limit() {
        let lines = ["  if (Primeiro and Segundo) or not Terceiro then WriteLn('é ação');", "\t\ta b\tc d", "          x", "a    b     c"];
        for line in lines {
            for limit in 1..80 {
                let list = segments(line, Some(limit));
                assert_eq!((list[0].from, list[list.len() - 1].to), (0, line.len()));
                for pair in list.windows(2) {
                    assert_eq!(pair[0].to, pair[1].from);
                }
                for part in &list {
                    let text = line[part.from..part.to].trim_end();
                    let size = part.indent + text.chars().map(width).sum::<usize>();
                    assert!(size <= limit || text.chars().count() <= 1, "{limit}: {text:?}");
                    assert!(part.to > part.from);
                }
            }
        }
    }

    #[test]
    fn finds_lines_from_rows() {
        let lines = ["aa bb cc", "", "dd ee"].map(str::to_owned);
        let mut rows = Rows::default();
        rows.update((1, 1), &lines, None, Vec::new());
        assert_eq!((rows.total(), rows.first(2), rows.line_at(1)), (3, 2, (1, 0)));
        rows.update((1, 1), &lines, Some(6), Vec::new());
        let found: Vec<_> = (0..rows.total()).map(|r| rows.line_at(r)).collect();
        for (line, text) in lines.iter().enumerate() {
            assert_eq!(found.iter().filter(|f| f.0 == line).count(), segments(text, Some(6)).len());
        }
        assert_eq!(rows.line_at(999).0, 2);
    }

    #[test]
    fn hidden_lines_take_no_place() {
        let lines: Vec<String> = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
        let mut rows = Rows::default();
        rows.update((1, 0), &lines, None, vec![(1, 2)]);
        assert_eq!((rows.total(), rows.first(3)), (3, 1));
        assert_eq!([0, 1, 2].map(|row| rows.line_at(row).0), [0, 3, 4]);
        // Até o fim do arquivo
        rows.update((1, 0), &lines, None, vec![(3, 4)]);
        assert_eq!((rows.total(), rows.line_at(9).0), (3, 2));
        rows.update((1, 0), &lines, None, Vec::new());
        assert_eq!((rows.total(), rows.line_at(4).0), (5, 4));
    }
}
