#[allow(clippy::module_name_repetitions)]
pub mod amf0;
#[allow(clippy::module_name_repetitions)]
pub mod amf3;

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Deref;
use std::str::Utf8Error;

use bytes::Bytes;
use proptest::arbitrary::Arbitrary;
use proptest::prelude::*;
use proptest::prop_oneof;
use thiserror::Error;

const RECURSION_LIMIT: u8 = 15;

/// This is a wrapper around a [`bytes::Bytes`] that implements `Deref` to `str`.
///
/// it's used to represent strings deserialized from an AMF message without
/// copying the bytes into a `String` or checking for valid utf8 every time
/// you want to use the string. It can do this because the only way to construct
/// a [`String`] is by [`String::from_bytes`], which validates that the bytes
/// are valid utf8 beforehand.
#[allow(clippy::mutable_key_type)]
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub struct String {
    buffer: Bytes,
}

impl String {
    /// Creates a new [`String`] from a [`bytes::Bytes`].
    ///
    /// # Errors
    ///
    /// Returns `Err` if `bytes` is not valid UTF-8.
    pub(crate) fn from_bytes(bytes: Bytes) -> Result<Self, Error> {
        match std::str::from_utf8(&bytes) {
            Ok(_) => Ok(Self { buffer: bytes }),
            Err(err) => Err(Error::Utf8Error(err)),
        }
    }

    /// Get a shallow copy of the underlying buffer.
    pub(crate) fn get_buffer(&self) -> Bytes {
        self.buffer.clone()
    }
}

impl Deref for String {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        // SAFETY: self.buffer is always valid utf8 because the only way to construct a Self
        // is by Self::from_bytes, which validates that the buffer is valid utf8.
        // Bytes is also guaranteed to not mutate from under us because of the Deref impl.
        // Since there's no 'guard', there can be no 'unlock' for any interior mutability,
        // so such a mutable impl would be unsound.
        unsafe { std::str::from_utf8_unchecked(&self.buffer) }
    }
}

#[allow(clippy::fallible_impl_from)]
impl From<&'static str> for String {
    fn from(value: &'static str) -> Self {
        // We can unwrap here because &str are guaranteed to be valid utf8, and
        // Self::from_bytes only fails if the bytes are not valid utf8.
        Self::from_bytes(Bytes::from_static(value.as_bytes())).expect("str to be valid UTF-8")
    }
}

#[allow(clippy::fallible_impl_from)]
impl From<std::string::String> for String {
    fn from(value: std::string::String) -> Self {
        // See above comment.
        Self::from_bytes(Bytes::from(value)).expect("str to be valid UTF-8")
    }
}

/// This represents values deserialized both from AMF0 and AMF3 messages.
///
/// This implies that deserializing either a AMF0 or AMF3 is lossy with type information
/// because there are far less variants in this enum than there are AMF0 or AMF3 types.
///
/// This is done for the sake of simplicity because RTMP control messages only
/// ever use (most) of these types. We're also more error tolerant because we don't
/// differentiate between some types. You decide whether that's good or not. Some
/// AMF types could not be reasonably represented only using the types RTMP control
/// messages use, though, I.E. [`Value::Vector`] and [`Value::Dictionary`].
///
/// The only way to serialize a `Value` is [`Value::serialize_as_amf0`], which panics when attempting to
/// serialize a [`Value::Dictionary`] or [`Value::Vector`]. So don't construct those yourself.
///
/// The exact mappings between AMF types and `Value` variants are documented in the
/// [`amf3::Deserializer::deserialize`], [`amf0::Deserializer::deserialize`],
/// and [`Value::serialize_as_amf0`] docs.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Object(HashMap<String, Self>),
    Vector(Bytes),
    Dictionary(Vec<(Self, Self)>),
}

impl Value {
    pub(crate) const fn assume_string(&self) -> Result<&String, Error> {
        match self {
            Self::String(string) => Ok(string),
            _ => Err(Error::WrongValueType),
        }
    }

    pub(crate) const fn assume_number(&self) -> Result<f64, Error> {
        match self {
            Self::Number(number) => Ok(*number),
            _ => Err(Error::WrongValueType),
        }
    }

    pub(crate) const fn assume_bool(&self) -> Result<bool, Error> {
        match self {
            Self::Boolean(bool) => Ok(*bool),
            _ => Err(Error::WrongValueType),
        }
    }

    pub(crate) const fn assume_object(&self) -> Result<&HashMap<String, Self>, Error> {
        match self {
            Self::Object(object) => Ok(object),
            _ => Err(Error::WrongValueType),
        }
    }

    pub(crate) const fn assume_null(&self) -> Result<(), Error> {
        match self {
            Self::Null => Ok(()),
            _ => Err(Error::WrongValueType),
        }
    }
}

impl Arbitrary for Value {
    type Parameters = ();

    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        let leaf = prop_oneof![
            Just(Self::Null),
            any::<bool>().prop_map(Self::Boolean),
            any::<f64>().prop_map(Self::Number),
            any::<std::string::String>().prop_map(|string| Self::String(String::from(string)))
        ];
        leaf.prop_recursive(3, 100, 10, |inner| {
            prop_oneof![prop::collection::hash_map(
                any::<std::string::String>().prop_map(String::from),
                inner,
                0..10
            )
            .prop_map(Self::Object)]
        })
        .boxed()
    }

    type Strategy = BoxedStrategy<Self>;
}

impl Arbitrary for String {
    type Parameters = ();

    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        ".*".prop_map(Self::from)
    }

    type Strategy = prop::strategy::Map<&'static str, fn(std::string::String) -> Self>;
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("There were not enough bytes to deserialize")]
    NotEnoughBytes,
    #[error("Encountered an AMF value with an invalid type")]
    InvalidType,
    #[error("Encountered an AMF reference with an out of bounds index")]
    InvalidReferenceIndex,
    #[error("Encountered a circular reference with an AMF reference")]
    CircularReference,
    #[error("Encountered an externalizable object which is not supported")]
    ExternalizableType,
    #[error("Received an AMF value with an incorrect type")]
    WrongValueType,
    #[error("Received an AMF value recursing too many times")]
    ReachedRecursionLimit,
    #[error(transparent)]
    Utf8Error(#[from] Utf8Error),
}
