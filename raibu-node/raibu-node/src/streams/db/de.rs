use std::collections::btree_map::IntoIter as BTreeMapIter;
use std::vec::IntoIter as VecIter;

use convex::Value;
use serde::{
    de::{self, DeserializeOwned, DeserializeSeed, MapAccess, SeqAccess, Visitor},
    forward_to_deserialize_any,
};

use super::SerdeError;

pub struct Deserializer {
    input: Option<Value>,
}

impl Deserializer {
    pub fn from_convex_value<T>(input: Value) -> Result<T, SerdeError>
    where
        T: DeserializeOwned,
    {
        let mut deserializer = Self { input: Some(input) };

        T::deserialize(&mut deserializer)
    }
}

impl<'de> de::Deserializer<'de> for &mut Deserializer {
    type Error = SerdeError;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, SerdeError>
    where
        V: Visitor<'de>,
    {
        match self.input.take().unwrap() {
            Value::Null => visitor.visit_none(),
            Value::Int64(int) => visitor.visit_i64(int),
            Value::Float64(float) => visitor.visit_f64(float),
            Value::Boolean(bool) => visitor.visit_bool(bool),
            Value::String(string) => visitor.visit_string(string),
            Value::Bytes(items) => visitor.visit_byte_buf(items),
            Value::Array(array) => visitor.visit_seq(SequenceDeserializer {
                array: array.into_iter(),
            }),
            Value::Object(map) => visitor.visit_map(ObjectDeserializer {
                map: map.into_iter(),
                stored: None,
            }),
        }
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: Visitor<'de>,
    {
        if matches!(self.input, Some(Value::Null)) {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

struct SequenceDeserializer {
    array: VecIter<Value>,
}

impl<'de> SeqAccess<'de> for SequenceDeserializer {
    type Error = SerdeError;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, Self::Error>
    where
        T: DeserializeSeed<'de>,
    {
        self.array
            .next()
            .map(|value| seed.deserialize(&mut Deserializer { input: Some(value) }))
            .transpose()
    }
}

struct ObjectDeserializer {
    map: BTreeMapIter<String, Value>,
    stored: Option<Value>,
}

impl<'de> MapAccess<'de> for ObjectDeserializer {
    type Error = SerdeError;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error>
    where
        K: DeserializeSeed<'de>,
    {
        let Some((key, value)) = self.map.next() else {
            return Ok(None);
        };

        self.stored = Some(value);

        Some(seed.deserialize(&mut Deserializer {
            input: Some(Value::String(key)),
        }))
        .transpose()
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: DeserializeSeed<'de>,
    {
        seed.deserialize(&mut Deserializer {
            input: Some(
                self.stored
                    .take()
                    .expect("next_seed_key must be called first"),
            ),
        })
    }

    fn next_entry_seed<K, V>(
        &mut self,
        kseed: K,
        vseed: V,
    ) -> Result<Option<(K::Value, V::Value)>, Self::Error>
    where
        K: DeserializeSeed<'de>,
        V: DeserializeSeed<'de>,
    {
        self.map
            .next()
            .map(|(key, value)| {
                Ok((
                    kseed.deserialize(&mut Deserializer {
                        input: Some(Value::String(key)),
                    })?,
                    vseed.deserialize(&mut Deserializer { input: Some(value) })?,
                ))
            })
            .transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.map.len())
    }
}
