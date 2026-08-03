use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use crate::{Grapheme, Graphemes, GraphemesError};

/// A grapheme cluster kind.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum GraphemeKind {
    Empty,
    Inline,
    Extended,
}

/// A source value that can be converted into an [`Grapheme`].
///
/// See [`ExtendedSource`] and [`InlineSource`] for more details.
///
/// # Examples
///
/// ```
/// # use kosmos::{Grapheme, Graphemes};
/// let mut arena = Graphemes::new();
/// let extended = Grapheme::new(("👩‍👩‍👧‍👦", &mut arena));
/// let inline = Grapheme::new('A');
/// ```
pub const trait Source {
    fn try_into(self) -> Result<Grapheme, GraphemesError>;
    fn into(self) -> Grapheme
    where
        Self: Sized,
    {
        match self.try_into() {
            Ok(g) => g,
            Err(_err) => panic!("failed to convert into grapheme"),
        }
    }

    fn kind(&self) -> GraphemeKind;
}

pub const trait SourceWidth: [const] Source {
    fn source_width(&self) -> Option<usize>;
}

const impl Source for Grapheme {
    fn try_into(self) -> Result<Grapheme, GraphemesError> {
        Ok(self)
    }
    fn kind(&self) -> GraphemeKind {
        Grapheme::kind(self)
    }
}

impl SourceWidth for Grapheme {
    fn source_width(&self) -> Option<usize> {
        Grapheme::width(self)
    }
}

const impl Source for char {
    fn try_into(self) -> Result<Grapheme, GraphemesError> {
        Ok(Source::into(self))
    }

    fn into(self) -> Grapheme {
        let mut bytes = [0; Grapheme::MAX_LEN];
        self.encode_utf8(&mut bytes);
        Grapheme::from_bytes_unchecked(bytes)
    }
    
    fn kind(&self) -> GraphemeKind {
        GraphemeKind::Inline
    }
}

impl SourceWidth for char {
    fn source_width(&self) -> Option<usize> {
        UnicodeWidthChar::width(*self)
    }
}

const impl Source for &str {
    fn try_into(self) -> Result<Grapheme, GraphemesError> {
        match self.len() {
            0 => Ok(Grapheme::EMPTY),
            1..=Grapheme::MAX_LEN => {
                let mut bytes = [0; Grapheme::MAX_LEN];
                bytes[..self.len()].copy_from_slice(self.as_bytes());
                Ok(Grapheme::from_bytes_unchecked(bytes))
            }
            len => Err(GraphemesError::RequiresArena { len }),
        }
    }
    fn kind(&self) -> GraphemeKind {
        match self.len() {
            0 => GraphemeKind::Empty,
            1..=Grapheme::MAX_LEN => GraphemeKind::Inline,
            _ => GraphemeKind::Extended,
        }
    }
}

impl SourceWidth for &str {
    fn source_width(&self) -> Option<usize> {
        Some(UnicodeWidthStr::width(*self))
    }
}

impl Source for Extended<'_> {
    fn try_into(self) -> Result<Grapheme, GraphemesError> {
        let (str, arena) = self;
        match str.len() {
            0 => Ok(Grapheme::EMPTY),
            1..=Grapheme::MAX_LEN => {
                let mut bytes = [0; Grapheme::MAX_LEN];
                bytes[..str.len()].copy_from_slice(str.as_bytes());
                Ok(Grapheme::from_bytes_unchecked(bytes))
            }
            _ => arena.try_insert(str),
        }
    }
    fn kind(&self) -> GraphemeKind {
        match self.0.len() {
            0 => GraphemeKind::Empty,
            1..=Grapheme::MAX_LEN => GraphemeKind::Inline,
            _ => GraphemeKind::Extended,
        }
    }
}

impl SourceWidth for Extended<'_> {
    fn source_width(&self) -> Option<usize> {
        let (str, _) = self;
        Some(UnicodeWidthStr::width(*str))
    }
}

/// A source value that can be converted into an inline [`Grapheme`].
///
/// # Examples
///
/// ```
/// # use kosmos::Grapheme;
/// let grapheme = Grapheme::new('a');
/// assert_eq!(grapheme.as_inline_str(), "a");
/// ```
pub const trait InlineSource: [const] Source {}
const impl InlineSource for Grapheme {}
const impl InlineSource for char {}
const impl InlineSource for &str {}

pub trait InlineSourceWidth: InlineSource + SourceWidth {
}
impl InlineSourceWidth for Grapheme {
   
}
impl InlineSourceWidth for char {
    
}
impl InlineSourceWidth for &str {
    
}

/// A source value that can be converted into an extended [`Grapheme`].
///
/// Extended graphemes are stored in an [`Arena`](Graphemes). Use
/// [`.extended(&mut arena)`][`ExtendedBy::extended`] to create an extended grapheme from a string.
///
/// # Examples
///
/// ```
/// # use kosmos::{Grapheme, Graphemes};
/// let mut arena = Graphemes::new();
/// let grapheme = Grapheme::new(("👩‍👩‍👧‍👦", &mut arena));
/// assert_eq!(grapheme.as_str(&arena), "👩‍👩‍👧‍👦");
/// ```
pub const trait ExtendedSource: Source {}
const impl<'a> ExtendedSource for Extended<'a> {}

const impl ExtendedSource for Grapheme {}
pub const trait ExtendedSourceWidth: ExtendedSource + SourceWidth {}
const impl ExtendedSourceWidth for Extended<'_> {}
/// A pair of a value and a mutable reference to an arena.
pub type Extended<'a> = (&'a str, &'a mut Graphemes);
