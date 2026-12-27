// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::Cell;

use serde::de::{DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, Error, IntoDeserializer, MapAccess, SeqAccess, VariantAccess, Visitor};

use crate::Unpacked;

// Newtypes within newtypes: far more than any type nests, and few enough that a part said to hold itself ends.
const DEEP: usize = 64;

// Parts and texts said over and over make much of few bytes: past this no answer goes.
const MOST: u64 = 1 << 28;

struct Tables<'d> {
    texts: Vec<&'d str>,
    parts: Vec<&'d [u8]>,
    left: Cell<u64>,
}

struct Reader<'t, 'd> {
    tables: &'t Tables<'d>,
    deep: usize,
    left: &'d [u8],
}

pub(crate) fn unpacked<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unpacked> {
    let mut left = bytes;
    let texts = table(&mut left)?.into_iter().map(std::str::from_utf8).collect::<Result<_, _>>().map_err(Unpacked::custom)?;
    let parts = table(&mut left)?;
    let tables = Tables { texts, parts, left: Cell::new(MOST) };
    let mut reader = Reader { tables: &tables, deep: 0, left };
    let data = T::deserialize(&mut reader)?;
    match reader.left {
        [] => Ok(data),
        _ => Err(Unpacked::custom("more bytes than the data")),
    }
}

fn table<'d>(left: &mut &'d [u8]) -> Result<Vec<&'d [u8]>, Unpacked> {
    let count = number(left)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let len = number(left)?;
        out.push(taken(left, len)?);
    }
    Ok(out)
}

fn number(left: &mut &[u8]) -> Result<u64, Unpacked> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = taken(left, 1)?[0];
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
    }
    Err(Unpacked::custom("no number"))
}

fn taken<'d>(left: &mut &'d [u8], len: u64) -> Result<&'d [u8], Unpacked> {
    let (head, tail) = usize::try_from(len).ok().and_then(|len| left.split_at_checked(len)).ok_or_else(|| Unpacked::custom("cut short"))?;
    *left = tail;
    Ok(head)
}

impl<'d> Reader<'_, 'd> {
    fn number<T: TryFrom<u64>>(&mut self) -> Result<T, Unpacked> {
        T::try_from(number(&mut self.left)?).map_err(|_| Unpacked::custom("a number too large"))
    }

    fn signed<T: TryFrom<i64>>(&mut self) -> Result<T, Unpacked> {
        let value: u64 = self.number()?;
        T::try_from((value >> 1) as i64 ^ -((value & 1) as i64)).map_err(|_| Unpacked::custom("a number too large"))
    }

    fn text(&mut self) -> Result<&'d str, Unpacked> {
        let at: usize = self.number()?;
        let text = self.tables.texts.get(at).copied().ok_or_else(|| Unpacked::custom("a text that is not there"))?;
        self.made(text.len() as u64)?;
        Ok(text)
    }

    fn made(&self, much: u64) -> Result<(), Unpacked> {
        let left = self.tables.left.get().checked_sub(much).ok_or_else(|| Unpacked::custom("more data than any answer holds"))?;
        self.tables.left.set(left);
        Ok(())
    }

    fn flag(&mut self) -> Result<bool, Unpacked> {
        match self.number()? {
            0u8 => Ok(false),
            1 => Ok(true),
            _ => Err(Unpacked::custom("neither yes nor no")),
        }
    }
}

macro_rules! numbers {
    ($($read:ident $visit:ident $how:ident),*) => {$(
        fn $read<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
            visitor.$visit(self.$how()?)
        }
    )*};
}

macro_rules! unsaid {
    ($($read:ident),*) => {$(
        fn $read<V: Visitor<'d>>(self, _: V) -> Result<V::Value, Unpacked> {
            Err(Unpacked::custom("the bytes do not say what they hold"))
        }
    )*};
}

impl<'d> Deserializer<'d> for &mut Reader<'_, 'd> {
    type Error = Unpacked;

    fn is_human_readable(&self) -> bool {
        false
    }

    numbers!(
        deserialize_bool visit_bool flag, deserialize_i8 visit_i8 signed, deserialize_i16 visit_i16 signed, deserialize_i32 visit_i32 signed,
        deserialize_i64 visit_i64 signed, deserialize_u8 visit_u8 number, deserialize_u16 visit_u16 number, deserialize_u32 visit_u32 number,
        deserialize_u64 visit_u64 number, deserialize_str visit_borrowed_str text, deserialize_string visit_borrowed_str text
    );

    unsaid!(deserialize_any, deserialize_identifier, deserialize_ignored_any);

    fn deserialize_f32<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let bytes = taken(&mut self.left, 4)?;
        visitor.visit_f32(f32::from_le_bytes(bytes.try_into().map_err(Unpacked::custom)?))
    }

    fn deserialize_f64<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let bytes = taken(&mut self.left, 8)?;
        visitor.visit_f64(f64::from_le_bytes(bytes.try_into().map_err(Unpacked::custom)?))
    }

    fn deserialize_char<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let value = self.number()?;
        visitor.visit_char(char::from_u32(value).ok_or_else(|| Unpacked::custom("no character"))?)
    }

    fn deserialize_bytes<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let len = self.number()?;
        visitor.visit_borrowed_bytes(taken(&mut self.left, len)?)
    }

    fn deserialize_byte_buf<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        match self.flag()? {
            true => visitor.visit_some(self),
            false => visitor.visit_none(),
        }
    }

    fn deserialize_unit<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'d>>(self, _: &'static str, visitor: V) -> Result<V::Value, Unpacked> {
        visitor.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'d>>(self, _: &'static str, visitor: V) -> Result<V::Value, Unpacked> {
        let at: usize = self.number()?;
        let part = self.tables.parts.get(at).filter(|_| self.deep < DEEP).ok_or_else(|| Unpacked::custom("a part that is not there"))?;
        let mut within = Reader { tables: self.tables, deep: self.deep + 1, left: part };
        let value = visitor.visit_newtype_struct(&mut within)?;
        if within.left.is_empty() { Ok(value) } else { Err(Unpacked::custom("more bytes than the part")) }
    }

    fn deserialize_seq<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let left = self.number()?;
        visitor.visit_seq(Each { reader: self, left })
    }

    fn deserialize_tuple<V: Visitor<'d>>(self, len: usize, visitor: V) -> Result<V::Value, Unpacked> {
        visitor.visit_seq(Each { reader: self, left: len })
    }

    fn deserialize_tuple_struct<V: Visitor<'d>>(self, _: &'static str, len: usize, visitor: V) -> Result<V::Value, Unpacked> {
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_map<V: Visitor<'d>>(self, visitor: V) -> Result<V::Value, Unpacked> {
        let left = self.number()?;
        visitor.visit_map(Each { reader: self, left })
    }

    fn deserialize_struct<V: Visitor<'d>>(self, _: &'static str, fields: &'static [&'static str], visitor: V) -> Result<V::Value, Unpacked> {
        self.deserialize_tuple(fields.len(), visitor)
    }

    fn deserialize_enum<V: Visitor<'d>>(self, _: &'static str, _: &'static [&'static str], visitor: V) -> Result<V::Value, Unpacked> {
        visitor.visit_enum(self)
    }
}

struct Each<'r, 't, 'd> {
    reader: &'r mut Reader<'t, 'd>,
    left: usize,
}

impl<'d> SeqAccess<'d> for Each<'_, '_, 'd> {
    type Error = Unpacked;

    fn next_element_seed<T: DeserializeSeed<'d>>(&mut self, seed: T) -> Result<Option<T::Value>, Unpacked> {
        let Some(left) = self.left.checked_sub(1) else { return Ok(None) };
        self.left = left;
        self.reader.made(1)?;
        seed.deserialize(&mut *self.reader).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.left)
    }
}

impl<'d> MapAccess<'d> for Each<'_, '_, 'd> {
    type Error = Unpacked;

    fn next_key_seed<K: DeserializeSeed<'d>>(&mut self, seed: K) -> Result<Option<K::Value>, Unpacked> {
        self.next_element_seed(seed)
    }

    fn next_value_seed<V: DeserializeSeed<'d>>(&mut self, seed: V) -> Result<V::Value, Unpacked> {
        seed.deserialize(&mut *self.reader)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.left)
    }
}

impl<'d> EnumAccess<'d> for &mut Reader<'_, 'd> {
    type Error = Unpacked;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'d>>(self, seed: V) -> Result<(V::Value, Self), Unpacked> {
        let at: u32 = self.number()?;
        seed.deserialize(at.into_deserializer()).map(|variant: V::Value| (variant, self))
    }
}

impl<'d> VariantAccess<'d> for &mut Reader<'_, 'd> {
    type Error = Unpacked;

    fn unit_variant(self) -> Result<(), Unpacked> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'d>>(self, seed: T) -> Result<T::Value, Unpacked> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'d>>(self, len: usize, visitor: V) -> Result<V::Value, Unpacked> {
        self.deserialize_tuple(len, visitor)
    }

    fn struct_variant<V: Visitor<'d>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, Unpacked> {
        self.deserialize_tuple(fields.len(), visitor)
    }
}
