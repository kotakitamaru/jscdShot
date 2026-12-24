/// A downloadable model that reads one alphabet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    Cyrillic,
    Latin,
}

impl Pack {
    pub const ALL: [Self; 2] = [Self::Cyrillic, Self::Latin];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Cyrillic => "Cyrillic",
            Self::Latin => "Latin",
        }
    }

    /// What the alphabet looks like.
    pub const fn letters(self) -> &'static str {
        match self {
            Self::Cyrillic => "Жя",
            Self::Latin => "Aa",
        }
    }

    /// Everything that the model can read, one on each line.
    pub const fn alphabet(self) -> &'static str {
        match self {
            Self::Cyrillic => include_str!("../../assets/ocr/cyrillic.txt"),
            Self::Latin => include_str!("../../assets/ocr/latin.txt"),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pack| pack.name() == name)
    }

    /// The first ones are shown as examples.
    pub const fn languages(self) -> &'static [&'static str] {
        match self {
            Self::Cyrillic => &[
                "Ukrainian",
                "Bulgarian",
                "Serbian",
                "Kazakh",
                "Macedonian",
                "Belarusian",
                "Kyrgyz",
                "Mongolian",
                "Tajik",
                "Tatar",
                "Abkhaz",
                "Adyghe",
                "Avar",
                "Bashkir",
                "Buriat",
                "Chechen",
                "Chuvash",
                "Dargwa",
                "Ingush",
                "Kabardian",
                "Kalmyk",
                "Komi",
                "Lak",
                "Lezgian",
                "Mari",
                "Ossetian",
                "Russian",
                "Sakha",
                "Tabasaran",
                "Tuvinian",
                "Udmurt",
            ],
            Self::Latin => &[
                "English",
                "German",
                "Polish",
                "French",
                "Spanish",
                "Italian",
                "Portuguese",
                "Dutch",
                "Czech",
                "Romanian",
                "Afrikaans",
                "Albanian",
                "Azerbaijani",
                "Basque",
                "Bosnian",
                "Catalan",
                "Croatian",
                "Danish",
                "Estonian",
                "Finnish",
                "Galician",
                "Hungarian",
                "Icelandic",
                "Indonesian",
                "Irish",
                "Kurdish",
                "Latin",
                "Latvian",
                "Lithuanian",
                "Luxembourgish",
                "Malay",
                "Maltese",
                "Maori",
                "Norwegian",
                "Occitan",
                "Quechua",
                "Romansh",
                "Serbian",
                "Slovak",
                "Slovenian",
                "Swahili",
                "Swedish",
                "Tagalog",
                "Turkish",
                "Uzbek",
                "Welsh",
            ],
        }
    }

    /// In bytes.
    pub const fn size(self) -> u64 {
        match self {
            Self::Cyrillic => 8_048_799,
            Self::Latin => 8_042_023,
        }
    }

    pub const fn sha256(self) -> &'static str {
        match self {
            Self::Cyrillic => "5371ee1ddaa7983cc62d0818d99e982b6804638c85e4f960d59a574094e172e5",
            Self::Latin => "7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498",
        }
    }

    pub const fn url(self) -> &'static str {
        match self {
            Self::Cyrillic => {
                "https://huggingface.co/PaddlePaddle/cyrillic_PP-OCRv5_mobile_rec_onnx/resolve/2cef88145434beb8afa9dd82d77d799eb1ad7b29/inference.onnx"
            }
            Self::Latin => {
                "https://huggingface.co/PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx/resolve/89d3a50e2c27e2e7cceeab0e944c25c807d5db4f/inference.onnx"
            }
        }
    }
}
