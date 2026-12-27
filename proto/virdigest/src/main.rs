//! virdigest [--items | --show=NAME] FILE.vir...: a digest of what Verus reads from the file, without
//! the places in the source.
//!
//! The file holds places (`Span`) in nearly every node, so its own digest changes with
//! every edit. Verus uses places for messages only. The other parts that are left out
//! are the names for messages and the table of source files. A field or type that a
//! later Verus adds is in the digest, unless it is a `Span`.
use serde::{Serialize, ser};
use sha2::{Digest, Sha256};
use vir::ast::Krate;

#[derive(Debug)]
struct Error(String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl ser::Error for Error {
    fn custom<T: std::fmt::Display>(m: T) -> Self {
        Error(m.to_string())
    }
}
type Res = Result<(), Error>;

/// The parts are printed too if the second field is set.
struct Sum(Sha256, bool);
impl Sum {
    /// Every part has a tag and its length, so that no two values give the same bytes.
    fn put(&mut self, tag: u8, bytes: &[u8]) -> Res {
        if self.1 {
            println!("{} {}", tag as char, bytes.escape_ascii());
        }
        self.0.update([tag]);
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
        Ok(())
    }
}
/// A list, map or struct; `None` is a place, which adds nothing.
struct Parts<'a>(Option<&'a mut Sum>);
impl Parts<'_> {
    fn add<T: Serialize + ?Sized>(&mut self, v: &T) -> Res {
        match &mut self.0 {
            Some(s) => v.serialize(&mut **s),
            None => Ok(()),
        }
    }
    fn close(self) -> Res {
        match self.0 {
            Some(s) => s.put(b')', &[]),
            None => Ok(()),
        }
    }
}
macro_rules! numbers { ($($f:ident $t:ty),*) => { $(fn $f(self, v: $t) -> Res { self.put(b'n', &v.to_le_bytes()) })* } }
impl<'a> ser::Serializer for &'a mut Sum {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Parts<'a>;
    type SerializeTuple = Parts<'a>;
    type SerializeTupleStruct = Parts<'a>;
    type SerializeTupleVariant = Parts<'a>;
    type SerializeMap = Parts<'a>;
    type SerializeStruct = Parts<'a>;
    type SerializeStructVariant = Parts<'a>;
    numbers!(serialize_i8 i8, serialize_i16 i16, serialize_i32 i32, serialize_i64 i64, serialize_i128 i128,
        serialize_u8 u8, serialize_u16 u16, serialize_u32 u32, serialize_u64 u64, serialize_u128 u128,
        serialize_f32 f32, serialize_f64 f64);
    fn serialize_bool(self, v: bool) -> Res {
        self.put(b'b', &[v as u8])
    }
    fn serialize_char(self, v: char) -> Res {
        self.put(b'c', &(v as u32).to_le_bytes())
    }
    fn serialize_str(self, v: &str) -> Res {
        self.put(b's', v.as_bytes())
    }
    fn serialize_bytes(self, v: &[u8]) -> Res {
        self.put(b'y', v)
    }
    fn serialize_none(self) -> Res {
        self.put(b'0', &[])
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Res {
        self.put(b'1', &[])?;
        v.serialize(self)
    }
    fn serialize_unit(self) -> Res {
        self.put(b'u', &[])
    }
    fn serialize_unit_struct(self, n: &'static str) -> Res {
        self.put(b'U', n.as_bytes())
    }
    fn serialize_unit_variant(self, n: &'static str, _: u32, v: &'static str) -> Res {
        self.put(b'V', n.as_bytes())?;
        self.put(b'v', v.as_bytes())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, n: &'static str, v: &T) -> Res {
        self.put(b'N', n.as_bytes())?;
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(self, n: &'static str, i: u32, k: &'static str, v: &T) -> Res {
        self.serialize_unit_variant(n, i, k)?;
        v.serialize(self)
    }
    fn serialize_seq(self, n: Option<usize>) -> Result<Parts<'a>, Error> {
        self.put(b'(', &(n.unwrap_or(usize::MAX) as u64).to_le_bytes())?;
        Ok(Parts(Some(self)))
    }
    fn serialize_tuple(self, n: usize) -> Result<Parts<'a>, Error> {
        self.serialize_seq(Some(n))
    }
    fn serialize_tuple_struct(self, s: &'static str, n: usize) -> Result<Parts<'a>, Error> {
        self.put(b'S', s.as_bytes())?;
        self.serialize_seq(Some(n))
    }
    fn serialize_tuple_variant(self, s: &'static str, i: u32, k: &'static str, n: usize) -> Result<Parts<'a>, Error> {
        self.serialize_unit_variant(s, i, k)?;
        self.serialize_seq(Some(n))
    }
    fn serialize_map(self, n: Option<usize>) -> Result<Parts<'a>, Error> {
        self.serialize_seq(n)
    }
    fn serialize_struct(self, s: &'static str, n: usize) -> Result<Parts<'a>, Error> {
        if s == "Span" {
            return Ok(Parts(None));
        }
        self.serialize_tuple_struct(s, n)
    }
    fn serialize_struct_variant(self, s: &'static str, i: u32, k: &'static str, n: usize) -> Result<Parts<'a>, Error> {
        self.serialize_tuple_variant(s, i, k, n)
    }
}
macro_rules! lists { ($($t:ident $f:ident),*) => { $(impl ser::$t for Parts<'_> {
    type Ok = ();
    type Error = Error;
    fn $f<T: Serialize + ?Sized>(&mut self, v: &T) -> Res { self.add(v) }
    fn end(self) -> Res { self.close() }
})* } }
lists!(SerializeSeq serialize_element, SerializeTuple serialize_element, SerializeTupleStruct serialize_field,
    SerializeTupleVariant serialize_field);
macro_rules! fields { ($($t:ident),*) => { $(impl ser::$t for Parts<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, k: &'static str, v: &T) -> Res { self.add(k)?; self.add(v) }
    fn end(self) -> Res { self.close() }
})* } }
fields!(SerializeStruct, SerializeStructVariant);
impl ser::SerializeMap for Parts<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, v: &T) -> Res {
        self.add(v)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Res {
        self.add(v)
    }
    fn end(self) -> Res {
        self.close()
    }
}

fn digest<T: Serialize>(v: &T) -> String {
    let mut s = Sum(Sha256::new(), false);
    v.serialize(&mut s).expect("digest");
    s.0.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let mut items = false;
    let mut show = None;
    for name in std::env::args().skip(1) {
        if name == "--items" {
            items = true;
            continue;
        }
        if let Some(text) = name.strip_prefix("--show=") {
            show = Some(text.to_string());
            continue;
        }
        let mut file = std::io::BufReader::new(std::fs::File::open(&name).expect("open"));
        // rust_verify/src/import_export.rs of the pinned Verus writes the crate and then the table of files.
        let krate: Krate = bincode_next::serde::decode_from_std_read(&mut file, bincode_next::config::legacy()).expect("decode");
        let mut krate = (*krate).clone();
        krate.path_as_rust_names.clear();
        println!("{} {name}", digest(&krate));
        for f in krate.functions.iter().filter(|f| show.as_ref().is_some_and(|n| format!("{:?}", f.x.name).ends_with(n))) {
            f.serialize(&mut Sum(Sha256::new(), true)).expect("show");
        }
        if items {
            for f in &krate.functions {
                println!("  {} fn {:?}", &digest(f)[..16], f.x.name);
            }
            for (kind, sum, count) in [
                ("reveal groups", digest(&krate.reveal_groups), krate.reveal_groups.len()),
                ("datatypes", digest(&krate.datatypes), krate.datatypes.len()),
                ("traits", digest(&krate.traits), krate.traits.len()),
                ("trait impls", digest(&krate.trait_impls), krate.trait_impls.len()),
                ("associated types", digest(&krate.assoc_type_impls), krate.assoc_type_impls.len()),
                ("modules", digest(&krate.modules), krate.modules.len()),
                ("opaque types", digest(&krate.opaque_types), 0),
                ("external", digest(&(&krate.external_fns, &krate.external_types)), 0),
            ] {
                println!("  {} {kind} {count}", &sum[..16]);
            }
        }
    }
}
