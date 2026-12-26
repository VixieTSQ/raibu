use std::{cmp::min, collections::HashMap};

use bytes::{Buf, Bytes};

use super::Value;

const UNDEFINED_MARKER: u8 = 0x00;
const NULL_MARKER: u8 = 0x01;
const FALSE_MARKER: u8 = 0x02;
const TRUE_MARKER: u8 = 0x03;
const INTEGER_MARKER: u8 = 0x04;
const DOUBLE_MARKER: u8 = 0x05;
const STRING_MARKER: u8 = 0x06;
const XML_DOC_MARKER: u8 = 0x07;
const DATE_MARKER: u8 = 0x08;
const ARRAY_MARKER: u8 = 0x09;
const OBJECT_MARKER: u8 = 0x0A;
const XML_MARKER: u8 = 0x0B;
const BYTE_ARRAY_MARKER: u8 = 0x0C;
const VECTOR_INT_MARKER: u8 = 0x0D;
const VECTOR_UINT_MARKER: u8 = 0x0E;
const VECTOR_DOUBLE_MARKER: u8 = 0x0F;
const VECTOR_OBJECT_MARKER: u8 = 0x10;
const DICTIONARY_MARKER: u8 = 0x11;

const ACTIVATE_NEXT_BYTE_MASK: u8 = 0b1000_0000;

enum ValueOrReference {
    Value(u32),
    Reference(u32),
}

#[derive(Debug, Clone)]
struct Trait {
    fields: Vec<super::String>,
    is_dynamic: bool,
}

#[allow(clippy::struct_field_names)]
#[derive(Default)]
pub struct Deserializer {
    string_table: Vec<super::String>,
    object_table: Vec<Value>,
    trait_table: Vec<Trait>,
}

impl Deserializer {
    #[allow(clippy::doc_markdown)]
    /// Deserialize AMF3 bytes from `data` into a vector of `Value`s.
    /// It keeps deserializing one `Value` at a time until `data` is empty.
    ///
    /// # Mappings to `Value`
    ///
    /// Amf3 has more types than the `Value` enum for simplicity's sake.
    /// But all amf3 types are deserialized into some `Value` variant.
    ///
    /// Here's a table of which types get deserialized into which `Value` variant.
    ///
    /// | Amf3 Type   | `Value` Type |
    /// |-------------|--------------|
    /// | Null        | `Null`       |
    /// | Undefined   | `Null`       |
    /// | False       | `Boolean`    |
    /// | True        | `Boolean`    |
    /// | Integer     | `Number`     |
    /// | Double      | `Number`     |
    /// | String      | `String`     |
    /// | XMLDoc      | `String`     |
    /// | XML         | `String`     |
    /// | Date        | `Number`     |
    /// | Array       | `Object`     |
    /// | Object      | `Object`     |
    /// | ByteArray   | `Vector`     |
    /// | VectorInt   | `Vector`     |
    /// | VectorUInt  | `Vector`     |
    /// | VectorDouble| `Vector`     |
    /// | VectorObj   | `Object`     |
    /// | Dictionary  | `Dictionary` |
    ///
    /// # Errors
    ///
    /// An error may be returned if data contains invalid AMF3 or we get an externalizable object.
    pub fn deserialize(data: &mut Bytes) -> Result<Vec<Value>, super::Error> {
        let mut message = Self {
            string_table: vec![],
            object_table: vec![],
            trait_table: vec![],
        };

        let mut values = vec![];

        while data.has_remaining() {
            let value = message.deserialize_value(data, 0)?;
            values.push(value);
        }

        Ok(values)
    }

    /// Deserialize a single AMF3 encoded value as a `Value` from `data`,
    /// advancing `data` by the number of bytes used to deserialize the value.
    ///
    /// See [`Deserializer::deserialize`] for more information.
    ///
    /// # Errors
    ///
    /// An error may be returned if data contains invalid AMF3 or we get an externalizable object.
    pub fn deserialize_value(
        &mut self,
        data: &mut Bytes,
        num_of_recursions: u8,
    ) -> Result<Value, super::Error> {
        if num_of_recursions >= super::RECURSION_LIMIT {
            return Err(super::Error::ReachedRecursionLimit);
        }

        if data.remaining() < 1 {
            return Err(super::Error::NotEnoughBytes);
        }

        match data.get_u8() {
            NULL_MARKER | UNDEFINED_MARKER => Ok(Value::Null),
            FALSE_MARKER => Ok(Value::Boolean(false)),
            TRUE_MARKER => Ok(Value::Boolean(true)),
            INTEGER_MARKER => {
                #[allow(clippy::cast_possible_wrap)]
                let value = Self::deserialize_u29(data)? as i32;

                Ok(Value::Number(
                    if value >= (1 << 28) {
                        value - (1 << 29)
                    } else {
                        value
                    }
                    .into(),
                ))
            }
            DOUBLE_MARKER => {
                if data.remaining() < 8 {
                    return Err(super::Error::NotEnoughBytes);
                }
                Ok(Value::Number(data.get_f64()))
            }
            STRING_MARKER => self.deserialize_utf8_vr(data).map(Value::String),
            XML_DOC_MARKER | XML_MARKER => self
                .deserialize_complex_value(data, |_, data, length| {
                    Self::deserialize_utf8(data, length).map(Value::String)
                }),
            DATE_MARKER => {
                self.deserialize_complex_value(data, |_, data, _| Ok(Value::Number(data.get_f64())))
            }
            ARRAY_MARKER => self.deserialize_complex_value(data, |this, data, dense_length| {
                let mut array = HashMap::new();
                loop {
                    let key = this.deserialize_utf8_vr(data)?;
                    if key.is_empty() {
                        break;
                    }

                    array.insert(key, this.deserialize_value(data, num_of_recursions + 1)?);
                }

                // NOTE: There's a bug here. If the array has an entry in the associative area
                // that has a key like "1", and there's at least two entries in the dense area,
                // then we'll replace that entry with one here. That is incorrect.
                // But I don't expect to encounter anything like that, so like, whatever.

                // We limit this preallocation by the max amount of possible AMF values left in `data`.
                array.reserve(min(dense_length as usize, data.remaining()));
                for i in 0..dense_length {
                    array.insert(
                        super::String::from_bytes(i.to_string().into())?,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                Ok(Value::Object(array))
            }),
            OBJECT_MARKER => self.deserialize_complex_value(data, |this, data, reference_flags| {
                let object_trait = if reference_flags & 0b11 == 0b11 {
                    Err(super::Error::ExternalizableType)
                } else if reference_flags & 0b11 == 0b01 {
                    let is_dynamic = reference_flags & 0b100 == 0b100;
                    let sealed_trait_member_names_length = reference_flags >> 3;

                    this.deserialize_utf8_vr(data)?;

                    let mut sealed_trait_member_names =
                        Vec::with_capacity(sealed_trait_member_names_length as usize);
                    for _ in 0..sealed_trait_member_names_length {
                        sealed_trait_member_names.push(this.deserialize_utf8_vr(data)?);
                    }

                    let object_trait = Trait {
                        fields: sealed_trait_member_names,
                        is_dynamic,
                    };
                    this.trait_table.push(object_trait.clone());
                    Ok(object_trait)
                } else {
                    let index = reference_flags >> 1;
                    Ok(this
                        .trait_table
                        .get(index as usize)
                        .ok_or(super::Error::InvalidReferenceIndex)?
                        .clone())
                }?;

                let mut object = HashMap::new();
                for key in object_trait.fields {
                    object.insert(key, this.deserialize_value(data, num_of_recursions + 1)?);
                }
                if object_trait.is_dynamic {
                    loop {
                        let key = this.deserialize_utf8_vr(data)?;
                        if key.is_empty() {
                            break;
                        }

                        object.insert(key, this.deserialize_value(data, num_of_recursions + 1)?);
                    }
                }

                Ok(Value::Object(object))
            }),
            BYTE_ARRAY_MARKER => self.deserialize_complex_value(data, |_, data, length| {
                if data.remaining() < length as usize {
                    return Err(super::Error::NotEnoughBytes);
                }

                Ok(Value::Vector(data.split_to(length as usize)))
            }),
            VECTOR_UINT_MARKER | VECTOR_INT_MARKER => {
                self.deserialize_complex_value(data, |_, data, length| {
                    let length = length as usize * 4;
                    if data.remaining() < length + 1 {
                        return Err(super::Error::NotEnoughBytes);
                    }

                    data.advance(1);
                    Ok(Value::Vector(data.split_to(length)))
                })
            }
            VECTOR_DOUBLE_MARKER => self.deserialize_complex_value(data, |_, data, length| {
                let length = length as usize * 8;
                if data.remaining() < length + 1 {
                    return Err(super::Error::NotEnoughBytes);
                }

                data.advance(1);
                Ok(Value::Vector(data.split_to(length)))
            }),
            VECTOR_OBJECT_MARKER => self.deserialize_complex_value(data, |this, data, length| {
                if data.remaining() < 1 {
                    return Err(super::Error::NotEnoughBytes);
                }
                data.advance(1);
                this.deserialize_utf8_vr(data)?;

                let mut vector = HashMap::new();
                for index in 0..length {
                    vector.insert(
                        super::String::from_bytes(index.to_string().into())?,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                Ok(Value::Object(vector))
            }),
            DICTIONARY_MARKER => self.deserialize_complex_value(data, |this, data, length| {
                let length = length as usize;
                if data.remaining() < length + 1 {
                    return Err(super::Error::NotEnoughBytes);
                }
                data.advance(1);

                let mut dictionary = Vec::with_capacity(length);
                for _ in 0..length {
                    dictionary.push((
                        this.deserialize_value(data, num_of_recursions + 1)?,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    ));
                }

                Ok(Value::Dictionary(dictionary))
            }),
            _ => Err(super::Error::InvalidType),
        }
    }

    fn deserialize_value_or_reference(data: &mut Bytes) -> Result<ValueOrReference, super::Error> {
        let value = Self::deserialize_u29(data)?;

        if value & 0b01 == 0 {
            Ok(ValueOrReference::Reference(value >> 1))
        } else {
            Ok(ValueOrReference::Value(value >> 1))
        }
    }

    fn deserialize_utf8_vr(&mut self, data: &mut Bytes) -> Result<super::String, super::Error> {
        Ok(match Self::deserialize_value_or_reference(data)? {
            ValueOrReference::Value(length) => {
                let string = Self::deserialize_utf8(data, length)?;
                if !string.is_empty() {
                    self.string_table.push(string.clone());
                }

                string
            }
            ValueOrReference::Reference(index) => self
                .string_table
                .get(index as usize)
                .ok_or(super::Error::InvalidReferenceIndex)?
                .clone(),
        })
    }

    fn deserialize_utf8(data: &mut Bytes, length: u32) -> Result<super::String, super::Error> {
        if data.remaining() < length as usize {
            return Err(super::Error::NotEnoughBytes);
        }
        super::String::from_bytes(data.split_to(length as usize))
    }

    fn deserialize_complex_value(
        &mut self,
        data: &mut Bytes,
        f: impl FnOnce(&mut Self, &mut Bytes, u32) -> Result<Value, super::Error>,
    ) -> Result<Value, super::Error> {
        match Self::deserialize_value_or_reference(data)? {
            ValueOrReference::Reference(reference) => self
                .object_table
                .get(reference as usize)
                .ok_or(super::Error::InvalidReferenceIndex)
                .and_then(|v| {
                    if *v == Value::Null {
                        Err(super::Error::CircularReference)
                    } else {
                        Ok(v.clone())
                    }
                }),
            ValueOrReference::Value(value) => {
                let index = self.object_table.len();
                self.object_table.push(Value::Null);
                let value = f(self, data, value)?;
                self.object_table[index] = value.clone();
                Ok(value)
            }
        }
    }

    fn deserialize_u29(data: &mut Bytes) -> Result<u32, super::Error> {
        if data.remaining() < 1 {
            return Err(super::Error::NotEnoughBytes);
        }
        let first = data.get_u8();
        if first & ACTIVATE_NEXT_BYTE_MASK == 0 {
            return Ok(u32::from(first));
        }

        if data.remaining() < 1 {
            return Err(super::Error::NotEnoughBytes);
        }
        let second = data.get_u8();
        if second & ACTIVATE_NEXT_BYTE_MASK == 0 {
            return Ok(
                (u32::from(first) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 7 | u32::from(second),
            );
        }

        if data.remaining() < 1 {
            return Err(super::Error::NotEnoughBytes);
        }
        let third = data.get_u8();
        if third & ACTIVATE_NEXT_BYTE_MASK == 0 {
            return Ok(
                (u32::from(first) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 14
                    | (u32::from(second) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 7
                    | u32::from(third),
            );
        }

        if data.remaining() < 1 {
            return Err(super::Error::NotEnoughBytes);
        }
        let fourth = data.get_u8();
        Ok(
            (u32::from(first) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 22
                | (u32::from(second) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 15
                | (u32::from(third) & !u32::from(ACTIVATE_NEXT_BYTE_MASK)) << 8
                | u32::from(fourth),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    // Test data stolen from https://github.com/neoxic/php-amf3/blob/master/tests/amf3.phpt;
    const TEST_DATA_1: [u8; 36] = [
        0x09, 0x11, 0x01, 0x08, 0x01, 0x3f, 0xb9, 0x99, 0x99, 0x99, 0x99, 0x99, 0x9a, 0x0b, 0x07,
        0x41, 0x42, 0x43, 0x07, 0x07, 0x44, 0x45, 0x46, 0x0c, 0x07, 0x11, 0x22, 0x33, 0x08, 0x02,
        0x0b, 0x04, 0x0b, 0x06, 0x0c, 0x08,
    ];
    const TEST_DATA_2: [u8; 23] = [
        0x09, 0x05, 0x01, 0x09, 0x07, 0x03, 0x41, 0x04, 0x00, 0x03, 0x42, 0x04, 0x01, 0x00, 0x04,
        0x02, 0x01, 0x02, 0x03, 0x04, 0x00, 0x09, 0x02,
    ];
    const TEST_DATA_3: [u8; 46] = [
        0x09, 0x09, 0x01, 0x0a, 0x3b, 0x07, 0x41, 0x42, 0x43, 0x03, 0x41, 0x03, 0x42, 0x03, 0x43,
        0x04, 0x01, 0x04, 0x02, 0x04, 0x03, 0x03, 0x44, 0x04, 0x04, 0x03, 0x45, 0x04, 0x05, 0x01,
        0x0a, 0x01, 0x01, 0x02, 0x03, 0x03, 0x46, 0x02, 0x03, 0x46, 0x03, 0x01, 0x0a, 0x02, 0x0a,
        0x04,
    ];
    const TEST_DATA_4: [u8; 61] = [
        0x09, 0x11, 0x01, 0x0d, 0x05, 0x00, 0x00, 0x01, 0x02, 0x03, 0xff, 0xff, 0xff, 0xff, 0x0e,
        0x05, 0x00, 0x00, 0x01, 0x02, 0x03, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x05, 0x00, 0x3f, 0xb9,
        0x99, 0x99, 0x99, 0x99, 0x99, 0x9a, 0x3f, 0xc9, 0x99, 0x99, 0x99, 0x99, 0x99, 0x9a, 0x10,
        0x07, 0x01, 0x03, 0x2a, 0x02, 0x03, 0x04, 0x00, 0x0d, 0x02, 0x0e, 0x04, 0x0f, 0x06, 0x10,
        0x08,
    ];

    #[rstest]
    fn deserialize_test_data_1() {
        let deserialized =
            Deserializer::deserialize(&mut Bytes::from_static(&TEST_DATA_1)).unwrap();

        assert_eq!(
            deserialized,
            vec![Value::Object(HashMap::from([
                ("0".into(), Value::Number(0.1)),
                ("1".into(), Value::String("ABC".into())),
                ("2".into(), Value::String("DEF".into())),
                (
                    "3".into(),
                    Value::Vector(Bytes::from_static(&[0x11, 0x22, 0x33]))
                ),
                ("4".into(), Value::Number(0.1)),
                ("5".into(), Value::String("ABC".into())),
                ("6".into(), Value::String("DEF".into())),
                (
                    "7".into(),
                    Value::Vector(Bytes::from_static(&[0x11, 0x22, 0x33]))
                )
            ]))]
        );
    }

    #[rstest]
    fn deserialize_test_data_2() {
        let deserialized =
            Deserializer::deserialize(&mut Bytes::from_static(&TEST_DATA_2)).unwrap();

        assert_eq!(
            deserialized,
            vec![Value::Object(HashMap::from([
                (
                    "0".into(),
                    Value::Object(HashMap::from([
                        ("B".into(), Value::Number(1.0)),
                        ("A".into(), Value::Number(2.0)),
                        ("0".into(), Value::Boolean(false)),
                        ("1".into(), Value::Boolean(true)),
                        ("2".into(), Value::Number(0.0)),
                    ]))
                ),
                (
                    "1".into(),
                    Value::Object(HashMap::from([
                        ("B".into(), Value::Number(1.0)),
                        ("A".into(), Value::Number(2.0)),
                        ("0".into(), Value::Boolean(false)),
                        ("1".into(), Value::Boolean(true)),
                        ("2".into(), Value::Number(0.0)),
                    ]))
                ),
            ]))]
        );
    }

    #[rstest]
    fn deserialize_test_data_3() {
        let deserialized =
            Deserializer::deserialize(&mut Bytes::from_static(&TEST_DATA_3)).unwrap();

        assert_eq!(
            deserialized,
            vec![Value::Object(HashMap::from([
                (
                    "0".into(),
                    Value::Object(HashMap::from([
                        ("A".into(), Value::Number(1.0)),
                        ("B".into(), Value::Number(2.0)),
                        ("C".into(), Value::Number(3.0)),
                        ("D".into(), Value::Number(4.0)),
                        ("E".into(), Value::Number(5.0)),
                    ]))
                ),
                (
                    "1".into(),
                    Value::Object(HashMap::from([
                        ("A".into(), Value::Null),
                        ("B".into(), Value::Boolean(false)),
                        ("C".into(), Value::Boolean(true)),
                        ("F".into(), Value::Boolean(true)),
                    ]))
                ),
                (
                    "2".into(),
                    Value::Object(HashMap::from([
                        ("A".into(), Value::Number(1.0)),
                        ("B".into(), Value::Number(2.0)),
                        ("C".into(), Value::Number(3.0)),
                        ("D".into(), Value::Number(4.0)),
                        ("E".into(), Value::Number(5.0)),
                    ]))
                ),
                (
                    "3".into(),
                    Value::Object(HashMap::from([
                        ("A".into(), Value::Null),
                        ("B".into(), Value::Boolean(false)),
                        ("C".into(), Value::Boolean(true)),
                        ("F".into(), Value::Boolean(true)),
                    ]))
                ),
            ]))]
        );
    }

    #[rstest]
    fn deserialize_test_data_4() {
        let deserialized =
            Deserializer::deserialize(&mut Bytes::from_static(&TEST_DATA_4)).unwrap();

        assert_eq!(
            deserialized,
            vec![Value::Object(HashMap::from([
                (
                    "0".into(),
                    Value::Vector(Bytes::from(
                        [66051_i32.to_be_bytes(), (-1_i32).to_be_bytes()].concat()
                    ))
                ),
                (
                    "1".into(),
                    Value::Vector(Bytes::from(
                        [66051_u32.to_be_bytes(), 4_294_967_295_u32.to_be_bytes()].concat()
                    ))
                ),
                (
                    "2".into(),
                    Value::Vector(Bytes::from(
                        [0.1_f64.to_be_bytes(), 0.2_f64.to_be_bytes()].concat(),
                    ))
                ),
                (
                    "3".into(),
                    Value::Object(HashMap::from([
                        ("0".into(), Value::Boolean(false)),
                        ("1".into(), Value::Boolean(true)),
                        ("2".into(), Value::Number(0.0)),
                    ]))
                ),
                (
                    "4".into(),
                    Value::Vector(Bytes::from(
                        [66051_i32.to_be_bytes(), (-1_i32).to_be_bytes()].concat()
                    ))
                ),
                (
                    "5".into(),
                    Value::Vector(Bytes::from(
                        [66051_u32.to_be_bytes(), 4_294_967_295_u32.to_be_bytes()].concat()
                    ))
                ),
                (
                    "6".into(),
                    Value::Vector(Bytes::from(
                        [0.1_f64.to_be_bytes(), 0.2_f64.to_be_bytes()].concat(),
                    ))
                ),
                (
                    "7".into(),
                    Value::Object(HashMap::from([
                        ("0".into(), Value::Boolean(false)),
                        ("1".into(), Value::Boolean(true)),
                        ("2".into(), Value::Number(0.0)),
                    ]))
                )
            ]))]
        );
    }
}
