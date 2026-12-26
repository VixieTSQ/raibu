use std::{cmp::min, collections::HashMap};

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::Value;

const NUMBER_MARKER: u8 = 0x00;
const BOOLEAN_MARKER: u8 = 0x01;
const STRING_MARKER: u8 = 0x02;
const OBJECT_MARKER: u8 = 0x03;
const _MOVIE_CLIP_MARKER: u8 = 0x04; // Reserved, not supported.
const NULL_MARKER: u8 = 0x05;
const UNDEFINED_MARKER: u8 = 0x06;
const REFERENCE_MARKER: u8 = 0x07;
const ECMA_ARRAY_MARKER: u8 = 0x08;
const OBJECT_END_MARKER: u8 = 0x09;
const STRICT_ARRAY_MARKER: u8 = 0x0A;
const DATE_MARKER: u8 = 0x0B;
const LONG_STRING_MARKER: u8 = 0x0C;
const _UNSUPPORTED_MARKER: u8 = 0x0D;
const _RECORD_SET_MARKER: u8 = 0x0E; // Reserved, not supported.
const XML_DOCUMENT_MARKER: u8 = 0x0F;
const TYPED_OBJECT_MARKER: u8 = 0x10;
const AVM_PLUS_OBJECT_MARKER: u8 = 0x11;

impl Value {
    #[allow(clippy::doc_markdown)]
    /// Serialize the value as AMF0, into `output`.
    ///
    /// # Mappings from `Value` to AMF0
    ///
    /// | `Value` Type | AMF0 Type            |
    /// |--------------|----------------------|
    /// | `Number`     | Number               |
    /// | `Boolean`    | Boolean              |
    /// | `String`     | String or LongString |
    /// | `Object`     | Object               |
    /// | `Null`       | Null                 |
    /// | `Dictionary` | Unimplemented        |
    /// | `Vector`     | Unimplemented        |
    ///
    /// # Panics
    ///
    /// Panics if self contains a `Dictionary` or `Vector`.
    /// Panics if self contains a `String` that contains a string longer than [`u32::MAX`].
    /// Panics if self contains a `Object` that contains a field name longer than [`u16::MAX`].
    pub fn serialize_as_amf0(self, output: &mut BytesMut) {
        match self {
            Self::Number(num) => {
                output.put_u8(NUMBER_MARKER);
                output.put_f64(num);
            }
            Self::Boolean(bool) => {
                output.put_u8(BOOLEAN_MARKER);
                output.put_u8(u8::from(bool));
            }
            Self::String(string) => {
                let too_big_message = "Amf0 string too big to serialize";
                if string.len() <= u16::MAX.into() {
                    output.put_u8(STRING_MARKER);
                    output.put_u16(
                        string
                            .len()
                            .try_into()
                            .unwrap_or_else(|_| panic!("{too_big_message}")),
                    );
                } else {
                    output.put_u8(LONG_STRING_MARKER);
                    output.put_u32(
                        string
                            .len()
                            .try_into()
                            .unwrap_or_else(|_| panic!("{too_big_message}")),
                    );
                }

                output.put(string.get_buffer());
            }
            Self::Object(properties) => {
                output.put_u8(OBJECT_MARKER);
                for (name, property) in properties {
                    output.put_u16(name.len().try_into().unwrap_or_else(|_| {
                        panic!("Amf0 object property name too long to serialize")
                    }));
                    output.put(name.get_buffer());

                    property.serialize_as_amf0(output);
                }
                output.put_u16(0);
                output.put_u8(OBJECT_END_MARKER);
            }
            Self::Null => output.put_u8(NULL_MARKER),
            Self::Dictionary(_) | Self::Vector(_) => {
                unimplemented!("Serializing amf dictionaries or vectors is unimplemented")
            }
        }
    }
}

pub struct Deserializer {
    complex_table: Vec<Value>,
}

impl Deserializer {
    #[allow(clippy::doc_markdown)]
    /// Deserialize AMF0 bytes from `data` into a vector of `Value`s.
    /// It keeps deserializing one `Value` at a time until `data` is empty.
    ///
    /// # Mappings to `Value`
    ///
    /// Amf0 has more types than the `Value` enum for simplicity's sake.
    /// But all amf0 types are deserialized into some `Value` variant.
    ///
    /// Here's a table of which types get deserialized into which `Value` variant.
    ///
    /// | Amf0 Type   | `Value` Type |
    /// |-------------|--------------|
    /// | Number      | `Number`     |
    /// | Boolean     | `Boolean`    |
    /// | String      | `String`     |
    /// | LongString  | `String`     |
    /// | Object      | `Object`     |
    /// | Null        | `Null`       |
    /// | Undefined   | `Null`       |
    /// | Reference   | N/A          |
    /// | ECMAArray   | `Object`     |
    /// | ObjectEnd   | N/A          |
    /// | StrictArray | `Object`     |
    /// | XMLDoc      | `String`     |
    /// | Date        | `Number`     |
    /// | Unsupported | Error        |
    /// | RecordSet   | Error        |
    /// | MovieClip   | Error        |
    /// | TypedObj    | `Object`     |
    /// | AVMPlusObj  | N/A          |
    ///
    /// # Errors
    ///
    /// An error may be returned if data contains invalid AMF0.
    pub fn deserialize(data: &mut Bytes) -> Result<Vec<Value>, super::Error> {
        let mut message = Self {
            complex_table: vec![],
        };

        let mut values = vec![];
        while data.has_remaining() {
            let value = message.deserialize_value(data, 0)?;
            values.push(value);
        }

        Ok(values)
    }

    #[allow(clippy::mutable_key_type)]
    fn deserialize_value(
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
            NUMBER_MARKER => {
                if data.remaining() < 1 {
                    Err(super::Error::NotEnoughBytes)
                } else {
                    Ok(Value::Number(data.get_f64()))
                }
            }
            BOOLEAN_MARKER => {
                if data.remaining() < 1 {
                    Err(super::Error::NotEnoughBytes)
                } else {
                    Ok(Value::Boolean(data.get_u8() != 0))
                }
            }
            STRING_MARKER => Ok(Value::String(Self::deserialize_string(data)?)),
            OBJECT_MARKER => self.deserialize_complex_value(|this| {
                let mut object = HashMap::new();
                loop {
                    let property_name = Self::deserialize_string(data)?;
                    if property_name.is_empty()
                        && data.remaining() >= 1
                        && data[0] == OBJECT_END_MARKER
                    {
                        data.advance(1);
                        break;
                    }

                    object.insert(
                        property_name,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                this.complex_table.push(Value::Object(object.clone()));

                Ok(Value::Object(object))
            }),
            NULL_MARKER | UNDEFINED_MARKER => Ok(Value::Null),
            REFERENCE_MARKER => {
                if data.remaining() < 2 {
                    return Err(super::Error::NotEnoughBytes);
                }

                let table_index = data.get_u16();

                self.complex_table
                    .get(table_index as usize)
                    .ok_or(super::Error::CircularReference)
                    .and_then(|v: &Value| {
                        if *v == Value::Null {
                            Err(super::Error::CircularReference)
                        } else {
                            Ok(self
                                .complex_table
                                .get(table_index as usize)
                                .ok_or(super::Error::InvalidReferenceIndex)?
                                .clone())
                        }
                    })
            }
            ECMA_ARRAY_MARKER => self.deserialize_complex_value(|this| {
                if data.remaining() < 4 {
                    return Err(super::Error::NotEnoughBytes);
                }
                data.advance(4);

                let mut object = HashMap::new();
                loop {
                    let property_name = Self::deserialize_string(data)?;
                    if property_name.is_empty()
                        && data.remaining() >= 1
                        && data[0] == OBJECT_END_MARKER
                    {
                        data.advance(1);
                        break;
                    }

                    object.insert(
                        property_name,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                Ok(Value::Object(object))
            }),
            STRICT_ARRAY_MARKER => self.deserialize_complex_value(|this| {
                if data.remaining() < 4 {
                    return Err(super::Error::NotEnoughBytes);
                }
                let length = data.get_u32() as usize;

                // We limit this preallocation by the max amount of possible AMF values left in `data`.
                let mut array = HashMap::with_capacity(min(length, data.remaining()));
                for index in 0..length {
                    array.insert(
                        index.to_string().into(),
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                Ok(Value::Object(array))
            }),
            DATE_MARKER => {
                if data.remaining() < 10 {
                    return Err(super::Error::NotEnoughBytes);
                }
                let millis_since_epoch = data.get_f64();
                data.advance(2);

                Ok(Value::Number(millis_since_epoch))
            }
            LONG_STRING_MARKER | XML_DOCUMENT_MARKER => {
                Ok(Value::String(Self::deserialize_long_string(data)?))
            }
            TYPED_OBJECT_MARKER => self.deserialize_complex_value(|this| {
                Self::deserialize_string(data)?;
                let mut properties = HashMap::new();
                loop {
                    let property_name = Self::deserialize_string(data)?;
                    if property_name.is_empty()
                        && data.remaining() >= 1
                        && data[0] == OBJECT_END_MARKER
                    {
                        data.advance(1);
                        break;
                    }

                    properties.insert(
                        property_name,
                        this.deserialize_value(data, num_of_recursions + 1)?,
                    );
                }

                Ok(Value::Object(properties))
            }),
            AVM_PLUS_OBJECT_MARKER => {
                super::amf3::Deserializer::default().deserialize_value(data, num_of_recursions + 1)
            }
            _ => Err(super::Error::InvalidType),
        }
    }

    fn deserialize_string(data: &mut Bytes) -> Result<super::String, super::Error> {
        if data.remaining() < 2 {
            return Err(super::Error::NotEnoughBytes);
        }

        let length = data.get_u16().into();
        if data.remaining() < length {
            return Err(super::Error::NotEnoughBytes);
        }

        super::String::from_bytes(data.split_to(length))
    }

    fn deserialize_long_string(data: &mut Bytes) -> Result<super::String, super::Error> {
        if data.remaining() < 4 {
            return Err(super::Error::NotEnoughBytes);
        }

        let length = data.get_u32() as usize;
        if data.remaining() < length {
            return Err(super::Error::NotEnoughBytes);
        }

        super::String::from_bytes(data.split_to(length))
    }

    fn deserialize_complex_value(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<Value, super::Error>,
    ) -> Result<Value, super::Error> {
        let index = self.complex_table.len();
        self.complex_table.push(Value::Null);
        let value = f(self)?;
        self.complex_table[index] = value.clone();
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use proptest::prelude::*;

    const TEST_DATA: [u8; 266] = [
        0x02, 0x00, 0x07, 0x5F, 0x72, 0x65, 0x73, 0x75, 0x6C, 0x74, 0x00, 0x3F, 0xF0, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x06, 0x66, 0x6D, 0x73, 0x56, 0x65, 0x72, 0x02, 0x00,
        0x0E, 0x46, 0x4D, 0x53, 0x2F, 0x33, 0x2C, 0x35, 0x2C, 0x35, 0x2C, 0x32, 0x30, 0x30, 0x34,
        0x00, 0x0C, 0x63, 0x61, 0x70, 0x61, 0x62, 0x69, 0x6C, 0x69, 0x74, 0x69, 0x65, 0x73, 0x00,
        0x40, 0x3F, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x6D, 0x6F, 0x64, 0x65, 0x00,
        0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x03, 0x00, 0x05, 0x6C,
        0x65, 0x76, 0x65, 0x6C, 0x02, 0x00, 0x06, 0x73, 0x74, 0x61, 0x74, 0x75, 0x73, 0x00, 0x04,
        0x63, 0x6F, 0x64, 0x65, 0x02, 0x00, 0x1D, 0x4E, 0x65, 0x74, 0x43, 0x6F, 0x6E, 0x6E, 0x65,
        0x63, 0x74, 0x69, 0x6F, 0x6E, 0x2E, 0x43, 0x6F, 0x6E, 0x6E, 0x65, 0x63, 0x74, 0x2E, 0x53,
        0x75, 0x63, 0x63, 0x65, 0x73, 0x73, 0x00, 0x0B, 0x64, 0x65, 0x73, 0x63, 0x72, 0x69, 0x70,
        0x74, 0x69, 0x6F, 0x6E, 0x02, 0x00, 0x15, 0x43, 0x6F, 0x6E, 0x6E, 0x65, 0x63, 0x74, 0x69,
        0x6F, 0x6E, 0x20, 0x73, 0x75, 0x63, 0x63, 0x65, 0x65, 0x64, 0x65, 0x64, 0x2E, 0x00, 0x04,
        0x64, 0x61, 0x74, 0x61, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x07, 0x76, 0x65, 0x72, 0x73,
        0x69, 0x6F, 0x6E, 0x02, 0x00, 0x0A, 0x33, 0x2C, 0x35, 0x2C, 0x35, 0x2C, 0x32, 0x30, 0x30,
        0x34, 0x00, 0x00, 0x09, 0x00, 0x08, 0x63, 0x6C, 0x69, 0x65, 0x6E, 0x74, 0x49, 0x64, 0x00,
        0x41, 0xD7, 0x9B, 0x78, 0x7C, 0xC0, 0x00, 0x00, 0x00, 0x0E, 0x6F, 0x62, 0x6A, 0x65, 0x63,
        0x74, 0x45, 0x6E, 0x63, 0x6F, 0x64, 0x69, 0x6E, 0x67, 0x00, 0x40, 0x08, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x07, 0x00, 0x00, 0x11, 0x03,
    ];

    #[test]
    fn deserialize_big_object() {
        let foo = Value::Object(HashMap::from([
            ("fmsVer".into(), Value::String("FMS/3,5,5,2004".into())),
            ("capabilities".into(), Value::Number(31.0)),
            ("mode".into(), Value::Number(1.0)),
        ]));

        let deserialized = Deserializer::deserialize(&mut Bytes::from_static(&TEST_DATA)).unwrap();
        assert_eq!(
            deserialized,
            vec![
                Value::String("_result".into()),
                Value::Number(1.0),
                foo.clone(),
                Value::Object(HashMap::from([
                    ("level".into(), Value::String("status".into())),
                    (
                        "code".into(),
                        Value::String("NetConnection.Connect.Success".into())
                    ),
                    (
                        "description".into(),
                        Value::String("Connection succeeded.".into())
                    ),
                    (
                        "data".into(),
                        Value::Object(HashMap::from([(
                            "version".into(),
                            Value::String("3,5,5,2004".into())
                        )]))
                    ),
                    ("clientId".into(), Value::Number(1_584_259_571.0)),
                    ("objectEncoding".into(), Value::Number(3.0))
                ])),
                foo,
                Value::Boolean(true)
            ]
        );
    }

    proptest! {
        #[test]
        fn arbitrary_round_trip(
            value in any::<super::Value>()
        ) {
            let mut serialized = BytesMut::new();
            value.clone().serialize_as_amf0(&mut serialized);
            let deserialized = Deserializer::deserialize(&mut serialized.freeze()).unwrap();
            assert_eq!(deserialized.len(), 1);
            assert_eq!(value, deserialized[0]);
        }
    }
}
