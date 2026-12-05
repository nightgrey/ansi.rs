/// Creates an ANSI sequence.
///
/// You can use this macro to create your own ANSI sequence. All sequences are
/// created with this macro.
///
/// # Credits
///  <https://github.com/qwandor/anes-rs/blob/main/anes/src/macros.rs>
#[macro_export]

macro_rules! sequence {
    // Field-less struct
    // `struct Foo`
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident => |$this:ident, $w:ident| $write:block
    ) => {

        $(#[$meta])*
            #[derive(Copy, Clone, Debug, PartialEq)]
        $vis struct $name;

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };
    // Transparent struct
    // `struct Foo(field)`
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident(
            $(#[$field_meta:meta])*
            $field_vis:vis
            $field:ty
        )  => |$this:ident, $w:ident| $write:block
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        #[repr(transparent)]
        $vis struct $name($(#[$field_meta])* $field_vis $field);

        const impl $name {
            #[inline]
            pub fn value(&self) -> $field {
                self.0
            }
        }

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };

    // Multi-field struct
    // `struct Foo(field1, field2, ...)`
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident(
            $(
                $(#[$fields_meta:meta])*
                $field_vis:vis
                $fields:ty
            ),*
            $(,)?
        ) => |$this:ident, $w:ident| $write:block
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, Eq, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        $vis struct $name($($(#[$fields_meta])* $field_vis $fields),*);

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };
    // Struct
    // `struct Foo { fields, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$fields_meta:meta])*
                $field_vis:vis
                $fields:ident: $fields_ty:ty,
            )*
        } => |$this:ident, $w:ident| $write:block
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, Eq, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        $vis struct $name {
            $(
                $(#[$fields_meta])*
                pub $fields: $fields_ty,
            )*
        }

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };


    // Enum
    // `enum Foo { field = value, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $variant_value:expr
            ),*
            $(,)?
        } => |$this:ident, $w:ident| $write:block
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant = $variant_value,
            )*
        }

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };
    // `enum Foo { field, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident
            ),*
            $(,)?
        } => |$this:ident, $w:ident| $write:block
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )*
        }

        impl $crate::Escape for $name {
            #[allow(unused_mut)]
            #[allow(unused_variables)]
            fn escape(&self, mut $w: &mut dyn std::io::Write) -> std::io::Result<()> {
                let $this = self;
                $write
            }
        }
    };
}

/// Creates a plain ANSI-sequence type without an [`crate::Escape`] impl.
///
/// Same grammar as [`sequence`], minus the `=> |$this, $w| { … }` write
/// block: for types whose byte representation is provided elsewhere (e.g.
/// a hand-written `Display`/`escape` impl).
#[macro_export]
macro_rules! sequence_only {
    // Field-less struct
    // `struct Foo`
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident
    ) => {
        $(#[$meta])*
            #[derive(Copy, Clone, Debug, PartialEq)]
        $vis struct $name;
    };
    // Transparent struct
    // `struct Foo(field)`
    (
        $(#[$meta:meta])*
        $vis:vis struct $type:ident(
            $(#[$field_meta:meta])*
            $field_vis:vis
            $field:ty
        )
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        #[repr(transparent)]
        $vis struct $type($(#[$field_meta])* $field_vis $field);

        const impl $type {
            #[inline]
            pub fn value(&self) -> $field {
                self.0
            }
        }

    };

    // Multi-field struct
    // `struct Foo(field1, field2, ...)`
    (
        $(#[$meta:meta])*
        $vis:vis struct $type:ident(
            $(
                $(#[$fields_meta:meta])*
                $field_vis:vis
                $fields:ty
            ),*
            $(,)?
        )
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, Eq, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        $vis struct $type($($(#[$fields_meta])* $field_vis $fields),*);

    };
    // Struct
    // `struct Foo { fields, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis struct $type:ident {
            $(
                $(#[$fields_meta:meta])*
                $field_vis:vis
                $fields:ident: $fields_ty:ty,
            )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, Eq, PartialEq, derive_more::Constructor, derive_more::From, derive_more::Into)]
        $vis struct $type {
            $(
                $(#[$fields_meta])*
                pub $fields: $fields_ty,
            )*
        }

    };


    // Enum
    // `enum Foo { field = value, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $variant_value:expr
            ),*
            $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant = $variant_value,
            )*
        }
    };
    // `enum Foo { field, .. }`
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident
            ),*
            $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Copy, Clone, Debug, PartialEq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )*
        }
    };
}

/// Implements [`crate::CostModel`] for a type.
///
/// `$calc` is a closure-style expression receiving `&self`:
///
/// ```ignore
/// cost!(Foo => |s| s.0.len());
/// ```
#[macro_export]
macro_rules! cost {
    ($ty:ident => $calc:expr) => {
        impl $crate::CostModel for $ty {
            #[inline]
            fn cost(&self) -> usize {
                $calc(self)
            }
        }
    };
}
