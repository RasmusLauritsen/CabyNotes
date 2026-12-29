use std::str;

const BOM: &[u8] = &[0xef, 0xbb, 0xbf];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
    Cr,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "Unix (LF)",
            Self::Crlf => "Windows (CRLF)",
            Self::Cr => "Mac (CR)",
        }
    }

    fn sequence(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
            Self::Cr => "\r",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    pub line_ending: LineEnding,
    pub bom: bool,
}

impl Format {
    pub fn encoding(self) -> &'static str {
        if self.bom { "UTF-8 with BOM" } else { "UTF-8" }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub text: String,
    pub format: Format,
}

impl Document {
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let bom = bytes.starts_with(BOM);
        let text = str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes))
            .map_err(|_| "This file is not valid UTF-8.")?;
        if text.contains('\0') {
            return Err("This file contains NUL characters.");
        }

        let crlf = text.matches("\r\n").count();
        let lf = text.matches('\n').count() - crlf;
        let cr = text.matches('\r').count() - crlf;
        let line_ending = if crlf > 0 && crlf >= lf && crlf >= cr {
            LineEnding::Crlf
        } else if cr > lf {
            LineEnding::Cr
        } else {
            LineEnding::Lf
        };

        Ok(Self {
            text: normalize_newlines(text).into_owned(),
            format: Format { line_ending, bom },
        })
    }

    pub fn encode(text: &str, format: Format) -> Vec<u8> {
        let text = normalize_newlines(text);
        let mut bytes = Vec::with_capacity(text.len() + usize::from(format.bom) * BOM.len());
        if format.bom {
            bytes.extend_from_slice(BOM);
        }
        if format.line_ending == LineEnding::Lf {
            bytes.extend_from_slice(text.as_bytes());
        } else {
            bytes.extend_from_slice(text.replace('\n', format.line_ending.sequence()).as_bytes());
        }
        bytes
    }
}

fn normalize_newlines(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n").into()
    } else {
        text.into()
    }
}
