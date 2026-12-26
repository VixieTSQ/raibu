use std::collections::BTreeMap;

use convex::Value;
use serde::{
    Serialize,
    ser::{self, Error},
};

use super::SerdeError;

pub struct Serializer;

impl Serializer {
    pub fn to_convex_value<T>(s: &T) -> Result<Value, SerdeError>
    where
        T: Serialize,
    {
        s.serialize(&mut Self)
    }
}

impl ser::Serializer for &mut Serializer {
    type Ok = Value;

    type Error = SerdeError;

    type SerializeSeq = SequenceSerializer;
    type SerializeTuple = Self::SerializeSeq;
    type SerializeTupleStruct = Self::SerializeSeq;
    type SerializeTupleVariant = Self::SerializeSeq;
    type SerializeMap = ObjectSerializer;
    type SerializeStruct = Self::SerializeMap;
    type SerializeStructVariant = Self::SerializeMap;

    fn serialize_bool(self, v: bool) -> Result<Value, SerdeError> {
        Ok(Value::Boolean(v))
    }

    fn serialize_i8(self, v: i8) -> Result<Value, SerdeError> {
        self.serialize_i64(v.into())
    }
    fn serialize_i16(self, v: i16) -> Result<Value, SerdeError> {
        self.serialize_i64(v.into())
    }
    fn serialize_i32(self, v: i32) -> Result<Value, SerdeError> {
        self.serialize_i64(v.into())
    }
    fn serialize_i64(self, v: i64) -> Result<Value, SerdeError> {
        Ok(Value::Int64(v))
    }

    fn serialize_u8(self, _: u8) -> Result<Value, SerdeError> {
        unimplemented!()
    }
    fn serialize_u16(self, _: u16) -> Result<Value, SerdeError> {
        unimplemented!()
    }
    fn serialize_u32(self, _: u32) -> Result<Value, SerdeError> {
        unimplemented!()
    }
    fn serialize_u64(self, _: u64) -> Result<Value, SerdeError> {
        unimplemented!()
    }

    fn serialize_f32(self, v: f32) -> Result<Value, SerdeError> {
        self.serialize_f64(v.into())
    }
    fn serialize_f64(self, v: f64) -> Result<Value, SerdeError> {
        Ok(Value::Float64(v))
    }

    fn serialize_char(self, v: char) -> Result<Value, SerdeError> {
        self.serialize_str(&v.to_string())
    }

    fn serialize_str(self, v: &str) -> Result<Value, SerdeError> {
        Ok(Value::String(v.to_owned()))
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Value, SerdeError> {
        Ok(Value::Bytes(Vec::from(v)))
    }

    fn serialize_none(self) -> Result<Value, SerdeError> {
        Ok(Value::Null)
    }

    fn serialize_some<T>(self, value: &T) -> Result<Value, SerdeError>
    where
        T: ?Sized + Serialize,
    {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Value, SerdeError> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, SerdeError> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<Value, SerdeError> {
        self.serialize_str(variant)
    }

    fn serialize_newtype_struct<T>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Value, SerdeError>
    where
        T: ?Sized + Serialize,
    {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        value: &T,
    ) -> Result<Value, SerdeError>
    where
        T: ?Sized + Serialize,
    {
        value.serialize(&mut *self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, SerdeError> {
        Ok(SequenceSerializer {
            output: len.map_or_else(Vec::new, Vec::with_capacity),
        })
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, SerdeError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, SerdeError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, SerdeError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, SerdeError> {
        Ok(ObjectSerializer {
            output: BTreeMap::new(),
        })
    }

    fn serialize_struct(
        self,
        _: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, SerdeError> {
        self.serialize_map(Some(len))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, SerdeError> {
        self.serialize_map(Some(len))
    }
}

pub struct SequenceSerializer {
    output: Vec<Value>,
}

impl ser::SerializeSeq for SequenceSerializer {
    type Ok = Value;
    type Error = SerdeError;

    // Serialize a single element of the sequence.
    fn serialize_element<T>(&mut self, value: &T) -> Result<(), SerdeError>
    where
        T: ?Sized + Serialize,
    {
        self.output.push(value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Array(self.output))
    }
}

impl ser::SerializeTuple for SequenceSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.output.push(value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Array(self.output))
    }
}

impl ser::SerializeTupleStruct for SequenceSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.output.push(value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Array(self.output))
    }
}

impl ser::SerializeTupleVariant for SequenceSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.output.push(value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Array(self.output))
    }
}

pub struct ObjectSerializer {
    output: BTreeMap<String, Value>,
}

impl ser::SerializeMap for ObjectSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_key<T>(&mut self, _: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        unimplemented!();
    }

    fn serialize_value<T>(&mut self, _: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        unimplemented!();
    }

    fn serialize_entry<K, V>(&mut self, key: &K, value: &V) -> Result<(), Self::Error>
    where
        K: ?Sized + Serialize,
        V: ?Sized + Serialize,
    {
        let key = key.serialize(&mut Serializer)?;
        let Value::String(key) = key else {
            return Err(SerdeError::custom("object key must be string"));
        };

        self.output.insert(key, value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Object(self.output))
    }
}

impl ser::SerializeStruct for ObjectSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.output
            .insert(key.to_owned(), value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Object(self.output))
    }
}
impl ser::SerializeStructVariant for ObjectSerializer {
    type Ok = Value;
    type Error = SerdeError;

    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.output
            .insert(key.to_owned(), value.serialize(&mut Serializer)?);

        Ok(())
    }

    fn end(self) -> Result<Value, SerdeError> {
        Ok(Value::Object(self.output))
    }
}
