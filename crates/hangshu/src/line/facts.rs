macro_rules! bitset {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $flag:ident = $bit:expr, $label:literal;)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u8);

        impl $name {
            $($(#[$doc])* pub const $flag: Self = Self(1 << $bit);)*
            /// Nothing set.
            pub const NONE: Self = Self(0);

            /// Whether every flag of `other` is set.
            pub const fn has(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }

            /// Whether any flag of `other` is set.
            pub const fn intersects(self, other: Self) -> bool {
                self.0 & other.0 != 0
            }

            /// Both sets together.
            #[must_use]
            pub const fn with(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }

            #[allow(dead_code)]
            pub(crate) const fn without(self, other: Self) -> Self {
                Self(self.0 & !other.0)
            }

            #[allow(dead_code)]
            pub(crate) const fn bits(self) -> u8 {
                self.0
            }

            #[allow(dead_code)]
            pub(crate) const fn from_bits(bits: u8) -> Self {
                Self(bits)
            }

            /// Whether nothing is set.
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }

            /// The names of the set flags.
            pub fn names(self) -> impl Iterator<Item = &'static str> {
                [$((Self::$flag, $label)),*]
                    .into_iter()
                    .filter_map(move |(flag, label)| self.has(flag).then_some(label))
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, other: Self) -> Self {
                self.with(other)
            }
        }

        impl std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, other: Self) {
                *self = self.with(other);
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_set().entries(self.names()).finish()
            }
        }
    };
}

bitset! {
    /// What a line holds. A line can hold several things at once.
    Facts {
        /// Something outside every comment and string.
        CODE = 0, "code";
        /// Part of a string.
        STRING = 1, "string";
        /// Part of a comment.
        COMMENT = 2, "comment";
        /// Documentation: a doc comment, or with [`Facts::STRING`] a docstring.
        DOC = 3, "doc";
        /// Only whitespace; the other flags then say what it sits inside.
        BLANK = 4, "blank";
        /// Only a comment marker, such as a lone `//` or ` * `.
        BARE = 5, "bare";
    }
}

bitset! {
    /// What a line is, beyond shipped code that someone wrote.
    Roles {
        /// Test code.
        TEST = 0, "test";
        /// Benchmark code.
        BENCH = 1, "bench";
        /// Example code.
        EXAMPLE = 2, "example";
        /// Written by a tool; [`FileReport::generated`](crate::FileReport::generated) says how that is known.
        GENERATED = 3, "generated";
    }
}
