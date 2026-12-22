#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolKind {
    #[default]
    Select,
    Freehand,
    Arrow,
    Line,
    Rect,
    Ellipse,
    Blur,
    Text,
    Number,
}

impl ToolKind {
    pub const ALL: [ToolKind; 9] = [
        ToolKind::Select,
        ToolKind::Freehand,
        ToolKind::Arrow,
        ToolKind::Line,
        ToolKind::Rect,
        ToolKind::Ellipse,
        ToolKind::Blur,
        ToolKind::Text,
        ToolKind::Number,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ToolKind::Select => "Move",
            ToolKind::Freehand => "Pen",
            ToolKind::Arrow => "Arrow",
            ToolKind::Line => "Line",
            ToolKind::Rect => "Rectangle",
            ToolKind::Ellipse => "Circle",
            ToolKind::Blur => "Blur",
            ToolKind::Text => "Text",
            ToolKind::Number => "Number",
        }
    }

    pub const fn shortcut(self) -> char {
        match self {
            ToolKind::Select => 'V',
            ToolKind::Freehand => 'P',
            ToolKind::Arrow => 'A',
            ToolKind::Line => 'L',
            ToolKind::Rect => 'R',
            ToolKind::Ellipse => 'O',
            ToolKind::Blur => 'B',
            ToolKind::Text => 'T',
            ToolKind::Number => 'N',
        }
    }

    pub fn from_shortcut(letter: char) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.shortcut() == letter)
    }

    pub const fn can_fill(self) -> bool {
        matches!(self, ToolKind::Rect | ToolKind::Ellipse)
    }

    pub const fn is_drawing(self) -> bool {
        !matches!(self, ToolKind::Select)
    }
}
