#![cfg(target_pointer_width = "64")]

pub trait IntoUsize64Ext {
    fn into_usize(self) -> usize;
}

impl IntoUsize64Ext for u64 {
    // This is correct because of our requirement at the top of this file that
    // this only be compiled on 64 bit width targets, meaning u64 and usize
    // are the same bit width.
    #[allow(clippy::cast_possible_truncation)]
    fn into_usize(self) -> usize {
        self as usize
    }
}

impl IntoUsize64Ext for u32 {
    // See comment above.
    #[allow(clippy::cast_possible_truncation)]
    fn into_usize(self) -> usize {
        self as usize
    }
}
