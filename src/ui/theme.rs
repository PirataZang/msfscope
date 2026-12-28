//! Cores: só as 16 do terminal. Com NO_COLOR, usa só negrito/inverso.
//! Paleta vermelha/escura (o oposto do nscope). Erro é amarelo, não o vermelho
//! do destaque, para os dois nunca se confundirem.

use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub color: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::from_env()
    }
}

impl Theme {
    pub fn from_env() -> Theme {
        Theme {
            color: std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()),
        }
    }

    fn fg(&self, c: Color) -> Style {
        if self.color {
            Style::default().fg(c)
        } else {
            Style::default()
        }
    }

    pub fn normal(&self) -> Style {
        Style::default()
    }
    /// Destaque da interface: vermelho em negrito.
    pub fn accent(&self) -> Style {
        self.fg(Color::Red).add_modifier(Modifier::BOLD)
    }
    /// Nome de option / flag.
    pub fn flag(&self) -> Style {
        self.fg(Color::Magenta)
    }
    pub fn value(&self) -> Style {
        self.fg(Color::White)
    }
    pub fn ok(&self) -> Style {
        self.fg(Color::Green)
    }
    pub fn warn(&self) -> Style {
        self.fg(Color::Yellow)
    }
    /// Erro/falha: amarelo em negrito (nunca o vermelho do destaque).
    pub fn err(&self) -> Style {
        self.fg(Color::Yellow).add_modifier(Modifier::BOLD)
    }
    pub fn dim(&self) -> Style {
        if self.color {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default().add_modifier(Modifier::DIM)
        }
    }
    pub fn bold(&self) -> Style {
        Style::default().add_modifier(Modifier::BOLD)
    }
    pub fn program(&self) -> Style {
        self.fg(Color::Green).add_modifier(Modifier::BOLD)
    }
    /// Seleção: fundo vermelho, texto preto.
    pub fn selected(&self) -> Style {
        if self.color {
            Style::default().bg(Color::Red).fg(Color::Black)
        } else {
            Style::default().add_modifier(Modifier::REVERSED)
        }
    }
    pub fn tab_on(&self) -> Style {
        self.selected().add_modifier(Modifier::BOLD)
    }
    pub fn tab_off(&self) -> Style {
        self.dim()
    }
    pub fn border(&self) -> Style {
        self.dim()
    }

    /// Cor do rank do módulo (por confiabilidade).
    pub fn rank_style(&self, rank: i64) -> Style {
        match rank {
            600 => self.fg(Color::Green).add_modifier(Modifier::BOLD),
            500 => self.fg(Color::Green),
            400 => self.fg(Color::White),
            300 => self.fg(Color::Gray),
            200 => self.fg(Color::Yellow),
            100 => self.fg(Color::Yellow).add_modifier(Modifier::DIM),
            _ => self.dim(),
        }
    }
}
