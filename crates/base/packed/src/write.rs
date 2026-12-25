// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use serde::ser::{Error, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer};

use crate::Unpacked;

#[derive(Default)]
struct Writer {
    texts: Table,
    parts: Table,
    out: Vec<u8>,
}

#[derive(Default)]
struct Table {
    at: HashMap<Vec<u8>, u64>,
    all: Vec<u8>,
}

impl Table {
    fn place(&mut self, bytes: &[u8]) -> u64 {
        if let Some(&at) = self.at.get(bytes) {
            return at;
        }
        let at = self.at.len() as u64;
        number(&mut self.all, bytes.len() as u64);
        self.all.extend_from_slice(bytes);
        self.at.insert(bytes.to_vec(), at);
        at
    }
}

pub(crate) fn packed<T: Serialize + ?Sized>(data: &T) -> Result<Vec<u8>, Unpacked> {
    let mut writer = Writer::default();
    data.serialize(&mut writer)?;
    let mut out = Vec::new();
    for table in [&writer.texts, &writer.parts] {
        number(&mut out, table.at.len() as u64);
        out.extend_from_slice(&table.all);
    }
    out.extend(writer.out);
    Ok(out)
}

// Seven bits a byte, the lowest first, the top bit set on all but the last.
fn number(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

impl Writer {
    fn number(&mut self, value: u64) {
        number(&mut self.out, value);
    }

    fn counted(&mut self, len: Option<usize>) -> Result<&mut Self, Unpacked> {
        self.number(len.ok_or_else(|| Unpacked::custom("a list of no known length"))? as u64);
        Ok(self)
    }
}

impl<'a> Serializer for &'a mut Writer {
    type Ok = ();
    type Error = Unpacked;
    type SerializeSeq = &'a mut Writer;
    type SerializeTuple = &'a mut Writer;
    type SerializeTupleStruct = &'a mut Writer;
    type SerializeTupleVariant = &'a mut Writer;
    type SerializeMap = &'a mut Writer;
    type SerializeStruct = &'a mut Writer;
    type SerializeStructVariant = &'a mut Writer;

    fn is_human_readable(&self) -> bool {
        false
    }

    fn serialize_bool(self, value: bool) -> Result<(), Unpacked> {
        self.serialize_u64(value.into())
    }

    fn serialize_i8(self, value: i8) -> Result<(), Unpacked> {
        self.serialize_i64(value.into())
    }

    fn serialize_i16(self, value: i16) -> Result<(), Unpacked> {
        self.serialize_i64(value.into())
    }

    fn serialize_i32(self, value: i32) -> Result<(), Unpacked> {
        self.serialize_i64(value.into())
    }

    fn serialize_i64(self, value: i64) -> Result<(), Unpacked> {
        self.serialize_u64((value as u64) << 1 ^ (value >> 63) as u64)
    }

    fn serialize_u8(self, value: u8) -> Result<(), Unpacked> {
        self.serialize_u64(value.into())
    }

    fn serialize_u16(self, value: u16) -> Result<(), Unpacked> {
        self.serialize_u64(value.into())
    }

    fn serialize_u32(self, value: u32) -> Result<(), Unpacked> {
        self.serialize_u64(value.into())
    }

    fn serialize_u64(self, value: u64) -> Result<(), Unpacked> {
        self.number(value);
        Ok(())
    }

    fn serialize_f32(self, value: f32) -> Result<(), Unpacked> {
        self.out.extend(value.to_bits().to_le_bytes());
        Ok(())
    }

    fn serialize_f64(self, value: f64) -> Result<(), Unpacked> {
        self.out.extend(value.to_bits().to_le_bytes());
        Ok(())
    }

    fn serialize_char(self, value: char) -> Result<(), Unpacked> {
        self.serialize_u32(value.into())
    }

    fn serialize_str(self, value: &str) -> Result<(), Unpacked> {
        let at = self.texts.place(value.as_bytes());
        self.serialize_u64(at)
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<(), Unpacked> {
        self.number(value.len() as u64);
        self.out.extend_from_slice(value);
        Ok(())
    }

    fn serialize_none(self) -> Result<(), Unpacked> {
        self.serialize_bool(false)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Unpacked> {
        self.number(1);
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Unpacked> {
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Unpacked> {
        Ok(())
    }

    fn serialize_unit_variant(self, _: &'static str, at: u32, _: &'static str) -> Result<(), Unpacked> {
        self.serialize_u32(at)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, value: &T) -> Result<(), Unpacked> {
        let around = std::mem::take(&mut self.out);
        value.serialize(&mut *self)?;
        let part = std::mem::replace(&mut self.out, around);
        let at = self.parts.place(&part);
        self.serialize_u64(at)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(self, _: &'static str, at: u32, _: &'static str, value: &T) -> Result<(), Unpacked> {
        self.number(at.into());
        value.serialize(self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Unpacked> {
        self.counted(len)
    }

    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, Unpacked> {
        Ok(self)
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeTupleStruct, Unpacked> {
        Ok(self)
    }

    fn serialize_tuple_variant(self, _: &'static str, at: u32, _: &'static str, _: usize) -> Result<Self::SerializeTupleVariant, Unpacked> {
        self.number(at.into());
        Ok(self)
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Unpacked> {
        self.counted(len)
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeStruct, Unpacked> {
        Ok(self)
    }

    fn serialize_struct_variant(self, _: &'static str, at: u32, _: &'static str, _: usize) -> Result<Self::SerializeStructVariant, Unpacked> {
        self.number(at.into());
        Ok(self)
    }
}

macro_rules! each {
    ($($of:ident::$put:ident),*) => {$(
        impl $of for &mut Writer {
            type Ok = ();
            type Error = Unpacked;

            fn $put<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Unpacked> {
                value.serialize(&mut **self)
            }

            fn end(self) -> Result<(), Unpacked> {
                Ok(())
            }
        }
    )*};
}

each!(SerializeSeq::serialize_element, SerializeTuple::serialize_element, SerializeTupleStruct::serialize_field, SerializeTupleVariant::serialize_field);

macro_rules! named {
    ($($of:ident),*) => {$(
        impl $of for &mut Writer {
            type Ok = ();
            type Error = Unpacked;

            fn serialize_field<T: Serialize + ?Sized>(&mut self, _: &'static str, value: &T) -> Result<(), Unpacked> {
                value.serialize(&mut **self)
            }

            fn end(self) -> Result<(), Unpacked> {
                Ok(())
            }
        }
    )*};
}

named!(SerializeStruct, SerializeStructVariant);

impl SerializeMap for &mut Writer {
    type Ok = ();
    type Error = Unpacked;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Unpacked> {
        key.serialize(&mut **self)
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Unpacked> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Unpacked> {
        Ok(())
    }
}
