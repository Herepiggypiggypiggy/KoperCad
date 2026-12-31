//! Direct addresses (`%IX0.0`, `%QW66`) in the notations the I/O list
//! prints: IEC 61131 (`%IX4.3`), Siemens (`%I4.3`) and plain (`I4.3`).

use std::fmt;

/// Which image an address lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Space {
    Input,
    Output,
    Memory,
}

/// The size of the addressed location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Size {
    Bit,
    Byte,
    Word,
    DWord,
}

/// A direct address, normalized: `%I4.3` and `I4.3` are both `%IX4.3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address {
    pub space: Space,
    pub size: Size,
    pub byte: u32,
    /// Bit number, for a bit address; 0 otherwise.
    pub bit: u8,
}

impl Address {
    /// Reads an address in any supported notation. `None` when the text is
    /// not an address (Rockwell tags are not).
    pub fn parse(text: &str) -> Option<Address> {
        let t = text.trim();
        let t = t.strip_prefix('%').unwrap_or(t);
        let mut chars = t.chars();
        let space = match chars.next()?.to_ascii_uppercase() {
            'I' => Space::Input,
            'Q' => Space::Output,
            'M' => Space::Memory,
            _ => return None,
        };
        let rest = chars.as_str();
        let (size, rest) = match rest.chars().next()?.to_ascii_uppercase() {
            'X' => (Size::Bit, &rest[1..]),
            'B' => (Size::Byte, &rest[1..]),
            'W' => (Size::Word, &rest[1..]),
            'D' => (Size::DWord, &rest[1..]),
            c if c.is_ascii_digit() => (Size::Bit, rest),
            _ => return None,
        };
        if size == Size::Bit {
            let (byte, bit) = rest.split_once('.')?;
            let bit: u8 = bit.parse().ok().filter(|b| *b < 8)?;
            Some(Address {
                space,
                size,
                byte: byte.parse().ok()?,
                bit,
            })
        } else {
            Some(Address {
                space,
                size,
                byte: rest.parse().ok()?,
                bit: 0,
            })
        }
    }

    pub fn is_bit(&self) -> bool {
        self.size == Size::Bit
    }

    /// The bytes of the space the address covers, from the first and how many. The number of a
    /// word or double word IS its first byte, as the I/O list and From drawing write it: `%IW4`
    /// is bytes 4 and 5, `%QD8` bytes 8 to 11, a bit address `%QX4.1` byte 4. (A system that
    /// counts words, where `%IW4` is bytes 8 and 9, is not supported; the program check and From
    /// drawing use this rule. The simulated PLC keeps each address in its own cell: writing `%QB0`
    /// does not change `%QX0.0`.)
    fn span(&self) -> (u32, u32) {
        match self.size {
            Size::Bit | Size::Byte => (self.byte, 1),
            Size::Word => (self.byte, 2),
            Size::DWord => (self.byte, 4),
        }
    }

    /// Whether the two addresses cover any of the same storage: `%QW0` covers `%QX0.0`, but
    /// `%QX0.0` and `%QX0.1` are two different bits.
    pub fn overlaps(&self, other: &Address) -> bool {
        if self.space != other.space {
            return false;
        }
        let (a, al) = self.span();
        let (b, bl) = other.span();
        if a + al <= b || b + bl <= a {
            return false;
        }
        !(self.is_bit() && other.is_bit()) || self.bit == other.bit
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let space = match self.space {
            Space::Input => 'I',
            Space::Output => 'Q',
            Space::Memory => 'M',
        };
        match self.size {
            Size::Bit => write!(f, "%{space}X{}.{}", self.byte, self.bit),
            Size::Byte => write!(f, "%{space}B{}", self.byte),
            Size::Word => write!(f, "%{space}W{}", self.byte),
            Size::DWord => write!(f, "%{space}D{}", self.byte),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notations_normalize() {
        let iec = Address::parse("%IX4.3").unwrap();
        assert_eq!(Address::parse("%I4.3"), Some(iec));
        assert_eq!(Address::parse("I4.3"), Some(iec));
        assert_eq!(iec.to_string(), "%IX4.3");
        assert_eq!(Address::parse("%QW66").unwrap().to_string(), "%QW66");
        assert_eq!(Address::parse("QW66"), Address::parse("%QW66"));
    }

    #[test]
    fn addresses_overlap_by_the_storage_they_cover() {
        let a = |t: &str| Address::parse(t).unwrap();
        // The number of a word is its first byte: %IW4 is bytes 4 and 5.
        assert!(a("%IW4").overlaps(&a("%IX4.0")));
        assert!(a("%IW4").overlaps(&a("%IX5.7")));
        assert!(
            !a("%IW4").overlaps(&a("%IX8.0")),
            "a card from byte 8 is not %IW4"
        );
        assert!(a("%QW4").overlaps(&a("%QX4.0")));
        assert!(
            a("%QW64").overlaps(&a("%QW65")),
            "words one byte apart share a byte"
        );
        assert!(!a("%QW64").overlaps(&a("%QW66")));
        assert!(a("%QD0").overlaps(&a("%QW2")));
        assert!(!a("%QD0").overlaps(&a("%QW4")));
        assert!(!a("%QX0.0").overlaps(&a("%QX0.1")));
        assert!(!a("%QW0").overlaps(&a("%IW0")));
    }

    #[test]
    fn non_addresses_are_none() {
        assert_eq!(Address::parse("Local:3:I.Data.3"), None);
        assert_eq!(Address::parse("%IX4.9"), None);
        assert_eq!(Address::parse("start"), None);
    }
}
