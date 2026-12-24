use crate::ocr::recognizer::Word;

/// Letters that look the same, so the Cyrillic pack can return either.
const TWINS: [(char, char); 28] = [
    ('А', 'A'),
    ('В', 'B'),
    ('Е', 'E'),
    ('І', 'I'),
    ('К', 'K'),
    ('М', 'M'),
    ('Н', 'H'),
    ('О', 'O'),
    ('Р', 'P'),
    ('С', 'C'),
    ('Т', 'T'),
    ('Х', 'X'),
    ('У', 'Y'),
    ('Ї', 'Ï'),
    ('а', 'a'),
    ('е', 'e'),
    ('і', 'i'),
    ('о', 'o'),
    ('р', 'p'),
    ('с', 'c'),
    ('у', 'y'),
    ('х', 'x'),
    ('ї', 'ï'),
    ('ј', 'j'),
    ('ѕ', 's'),
    ('Ј', 'J'),
    ('Ӏ', 'l'),
    ('ӏ', 'l'),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alphabet {
    Cyrillic,
    Latin,
}

impl Alphabet {
    /// `None` if every letter could be from either.
    pub fn of(word: &str) -> Option<Self> {
        // Only a few languages of the Caucasus use it, and it is what the pack makes of an `l`.
        if word.contains(['Ӏ', 'ӏ']) {
            return Some(Self::Latin);
        }
        let is_twin = |c: char| c != 'l' && TWINS.iter().any(|(a, b)| c == *a || c == *b);
        let own = word.chars().filter(|&c| c.is_alphabetic() && !is_twin(c));
        let (cyrillic, latin): (Vec<char>, Vec<char>) = own.partition(|&c| is_cyrillic(c));
        match (cyrillic.len(), latin.len()) {
            (0, 0) => None,
            (cyrillic, latin) if cyrillic > latin => Some(Self::Cyrillic),
            _ => Some(Self::Latin),
        }
    }

    /// Replaces letters of the other alphabet with their twins from this one.
    pub fn unify(self, word: &str) -> String {
        let twin = |c: char| {
            TWINS.iter().find_map(|&(cyrillic, latin)| match self {
                Self::Cyrillic => (c == latin && c != 'l').then_some(cyrillic),
                Self::Latin => (c == cyrillic).then_some(latin),
            })
        };
        word.chars().map(|c| twin(c).unwrap_or(c)).collect()
    }
}

/// Words that could be either follow their neighbors, and very short ones the whole line.
pub fn of_words(words: &[Word]) -> Vec<Alphabet> {
    let known: Vec<_> = words.iter().map(|word| Alphabet::of(&word.text)).collect();
    let count = |alphabet| known.iter().filter(|a| **a == Some(alphabet)).count();
    let (cyrillic, latin) = (count(Alphabet::Cyrillic), count(Alphabet::Latin));
    let of_line = match cyrillic.cmp(&latin) {
        std::cmp::Ordering::Greater => Some(Alphabet::Cyrillic),
        std::cmp::Ordering::Less => Some(Alphabet::Latin),
        std::cmp::Ordering::Equal => None,
    };
    let nearest = |idx: usize| {
        (1..known.len()).find_map(|distance| {
            let before = idx.checked_sub(distance).and_then(|idx| known[idx]);
            before.or_else(|| known.get(idx + distance).copied().flatten())
        })
    };
    let alphabet = |(idx, word): (usize, &Word)| {
        let is_short = word.text.chars().count() <= 2;
        known[idx]
            .or(of_line.filter(|_| is_short))
            .or_else(|| nearest(idx))
            .unwrap_or(Alphabet::Latin)
    };
    words.iter().enumerate().map(alphabet).collect()
}

fn is_cyrillic(c: char) -> bool {
    ('\u{400}'..='\u{4ff}').contains(&c)
}
