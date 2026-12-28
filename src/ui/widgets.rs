//! Peças de desenho reaproveitadas de todas as telas. Portado do nscope.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Block;
use unicode_width::UnicodeWidthStr;

use super::theme::Theme;

pub fn block<'a>(t: &Theme, title: &str) -> Block<'a> {
    Block::bordered()
        .border_style(t.border())
        .title(Span::styled(format!(" {title} "), t.accent()))
}

pub fn inner(r: Rect) -> Rect {
    Rect {
        x: r.x + 1,
        y: r.y + 1,
        width: r.width.saturating_sub(2),
        height: r.height.saturating_sub(2),
    }
}

/// Uma linha dentro do retângulo `i`, no deslocamento vertical `y`.
pub fn line_at(i: Rect, y: u16) -> Rect {
    Rect {
        y: i.y + y,
        height: 1,
        ..i
    }
}

pub fn heading(t: &Theme, text: &str) -> Line<'static> {
    Line::from(Span::styled(
        text.to_uppercase(),
        t.dim().add_modifier(Modifier::BOLD),
    ))
}

/// Deslocamento de rolagem que mantém `selected` visível numa janela de `height`.
pub fn scroll_offset(offset: usize, selected: usize, height: usize, len: usize) -> usize {
    if len == 0 || height == 0 {
        return 0;
    }
    let mut off = offset.min(len.saturating_sub(1));
    if selected < off {
        off = selected;
    } else if selected >= off + height {
        off = selected + 1 - height;
    }
    off.min(len.saturating_sub(height.min(len)))
}

/// Quebra pedaços coloridos em linhas de até `width` colunas, preservando a cor.
pub fn wrap_spans(spans: &[Span<'static>], width: usize) -> Vec<Vec<Span<'static>>> {
    let width = width.max(1);
    let mut out: Vec<Vec<Span<'static>>> = vec![vec![]];
    let mut w = 0usize;
    for sp in spans {
        for (n, word) in sp.content.split(' ').enumerate() {
            let ww = word.width();
            let space = usize::from(n > 0 || w > 0);
            if w > 0 && ww <= width && w + space + ww > width {
                out.push(vec![]);
                w = 0;
            }
            if ww > width {
                let mut chunk = String::new();
                let mut cw = 0usize;
                for c in word.chars() {
                    let x = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                    if w + usize::from(w > 0) + cw + x > width && (w > 0 || cw > 0) {
                        let pre = if w > 0 { " " } else { "" };
                        out.last_mut()
                            .unwrap()
                            .push(Span::styled(format!("{pre}{chunk}"), sp.style));
                        out.push(vec![]);
                        (w, cw) = (0, 0);
                        chunk.clear();
                    }
                    chunk.push(c);
                    cw += x;
                }
                let pre = if w > 0 { " " } else { "" };
                w += pre.len() + cw;
                out.last_mut()
                    .unwrap()
                    .push(Span::styled(format!("{pre}{chunk}"), sp.style));
                continue;
            }
            let text = if w > 0 && n > 0 {
                format!(" {word}")
            } else {
                word.to_string()
            };
            w += text.width();
            if !text.is_empty() {
                out.last_mut().unwrap().push(Span::styled(text, sp.style));
            }
        }
    }
    out
}

/// Tabela de duas colunas: chave fixa à esquerda, texto quebrado à direita.
pub fn kv_lines(
    rows: &[(Vec<Span<'static>>, Vec<Span<'static>>)],
    width: usize,
    key_max: usize,
) -> Vec<Line<'static>> {
    let span_w = |v: &Vec<Span>| v.iter().map(|s| s.content.width()).sum::<usize>();
    let key_w = rows
        .iter()
        .map(|(k, _)| span_w(k))
        .max()
        .unwrap_or(0)
        .min(key_max);
    let col = key_w + 2;
    let stacked = width < col + 24;
    let mut out = Vec::new();
    for (k, v) in rows {
        let kw = span_w(k);
        if stacked || kw > key_w {
            out.push(Line::from(k.clone()));
            for l in wrap_spans(v, width.saturating_sub(2)) {
                let mut l2 = vec![Span::raw("  ")];
                l2.extend(l);
                out.push(Line::from(l2));
            }
            continue;
        }
        for (n, l) in wrap_spans(v, width - col).into_iter().enumerate() {
            let mut line = if n == 0 {
                let mut x = k.clone();
                x.push(Span::raw(" ".repeat(col - kw)));
                x
            } else {
                vec![Span::raw(" ".repeat(col))]
            };
            line.extend(l);
            out.push(Line::from(line));
        }
    }
    out
}

/// Texto simples quebrado em linhas de `width`, num estilo só.
pub fn para(text: &str, st: Style, width: usize) -> Vec<Line<'static>> {
    crate::util::wrap(&crate::util::clean_multiline(text), width)
        .into_iter()
        .map(|l| Line::styled(l, st))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_keeps_selection() {
        assert_eq!(scroll_offset(0, 0, 5, 20), 0);
        assert_eq!(scroll_offset(0, 7, 5, 20), 3);
        assert_eq!(scroll_offset(10, 2, 5, 20), 2);
        assert_eq!(scroll_offset(0, 0, 5, 0), 0);
    }
}
