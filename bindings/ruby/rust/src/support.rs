use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::r_hash::ForEach;
use magnus::rb_sys::AsRawValue;
use magnus::scan_args::{ScanArgsRequired, get_kwargs, scan_args};
use magnus::typed_data::Obj;
use magnus::{
    Error, Integer, IntoValue, RArray, RClass, RHash, RString, Ruby, Symbol, TypedData,
    Value as RValue,
};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};

pub(crate) trait Wrapped: TypedData {
    type Inner: PartialEq + Hash + fmt::Debug;
    fn inner(&self) -> &Self::Inner;

    fn inspect_value(&self) -> impl fmt::Debug + '_ {
        self.inner()
    }
}

macro_rules! wrapped {
    ($type:ty, $inner:ty) => {
        impl $crate::support::Wrapped for $type {
            type Inner = $inner;
            fn inner(&self) -> &$inner {
                &self.0
            }
        }
    };
}
pub(crate) use wrapped;

macro_rules! identity {
    ($class:expr, $type:ty) => {{
        $class.undef_default_alloc_func();
        $class.define_method("==", ::magnus::method!($crate::support::equal::<$type>, 1))?;
        $class.define_method(
            "eql?",
            ::magnus::method!($crate::support::equal::<$type>, 1),
        )?;
        $class.define_method(
            "hash",
            ::magnus::method!($crate::support::hash_code::<$type>, 0),
        )?;
        $class.define_method(
            "inspect",
            ::magnus::method!($crate::support::inspect::<$type>, 0),
        )?;
    }};
}
pub(crate) use identity;

pub(crate) fn equal<T: Wrapped>(this: &T, other: RValue) -> bool {
    <&T>::try_convert(other).is_ok_and(|other| this.inner() == other.inner())
}

pub(crate) fn hash_code<T: Wrapped>(this: &T) -> i64 {
    let mut hasher = DefaultHasher::new();
    this.inner().hash(&mut hasher);
    hasher.finish() as i64
}

pub(crate) fn inspect<T: Wrapped>(ruby: &Ruby, this: &T) -> String {
    format!("#<{} {:?}>", T::class_for(ruby, this), this.inspect_value())
}

pub(crate) fn argument_error(ruby: &Ruby, message: String) -> Error {
    Error::new(ruby.exception_arg_error(), message)
}

fn type_error(ruby: &Ruby, message: String) -> Error {
    Error::new(ruby.exception_type_error(), message)
}

pub(crate) fn unexpected(ruby: &Ruby, expected: &str, value: RValue) -> Error {
    type_error(
        ruby,
        format!("Expected {expected}, got {}", value.class().inspect()),
    )
}

pub(crate) fn check_depth(ruby: &Ruby, depth: usize, kind: &str) -> Result<(), Error> {
    if depth > core::NESTING_LIMIT {
        Err(argument_error(
            ruby,
            format!("{kind} nesting exceeds {} levels", core::NESTING_LIMIT),
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn required<T: ScanArgsRequired>(args: &[RValue], names: &[&str]) -> Result<T, Error> {
    let keywords: RHash = scan_args::<(), (), (), (), RHash, ()>(args)?.keywords;
    Ok(get_kwargs::<_, T, (), ()>(keywords, names, &[])?.required)
}

pub(crate) fn text(ruby: &Ruby, value: RValue) -> Result<String, Error> {
    RString::from_value(value)
        .ok_or_else(|| unexpected(ruby, "a String", value))?
        .to_string()
}

pub(crate) fn integer(ruby: &Ruby, value: RValue) -> Result<i64, Error> {
    Integer::from_value(value)
        .ok_or_else(|| unexpected(ruby, "an Integer", value))?
        .to_i64()
}

pub(crate) fn list(ruby: &Ruby, value: RValue) -> Result<RArray, Error> {
    Ok(RArray::from_value(value)
        .ok_or_else(|| unexpected(ruby, "an Array", value))?
        .dup())
}

pub(crate) fn texts(ruby: &Ruby, value: RValue) -> Result<Vec<String>, Error> {
    let items = list(ruby, value)?;
    (0..items.len())
        .map(|index| text(ruby, items.entry(index as isize)?))
        .collect()
}

pub(crate) fn frozen<T: TypedData>(ruby: &Ruby, data: T) -> Obj<T> {
    let object = ruby.obj_wrap(data);
    object.freeze();
    object
}

pub(crate) fn string(ruby: &Ruby, value: &str) -> RString {
    let string = ruby.str_new(value);
    string.freeze();
    string
}

pub(crate) fn array<T: IntoValue>(
    ruby: &Ruby,
    items: impl IntoIterator<Item = T>,
) -> Result<RArray, Error> {
    let result = ruby.ary_new();
    for item in items {
        result.push(item)?;
    }
    result.freeze();
    Ok(result)
}

pub(crate) fn strings(ruby: &Ruby, items: &[String]) -> Result<RArray, Error> {
    array(ruby, items.iter().map(|item| string(ruby, item)))
}

pub(crate) fn pairs<T: IntoValue>(
    ruby: &Ruby,
    items: impl IntoIterator<Item = (String, T)>,
) -> Result<RArray, Error> {
    let result = ruby.ary_new();
    for (name, item) in items {
        let entry = ruby.ary_new_capa(2);
        entry.push(string(ruby, &name))?;
        entry.push(item)?;
        entry.freeze();
        result.push(entry)?;
    }
    result.freeze();
    Ok(result)
}

pub(crate) fn objects<T: TypedData + Clone>(ruby: &Ruby, value: RValue) -> Result<Vec<T>, Error> {
    let items = list(ruby, value)?;
    (0..items.len())
        .map(|index| Ok(<&T>::try_convert(items.entry(index as isize)?)?.clone()))
        .collect()
}

pub(crate) fn named<T>(
    ruby: &Ruby,
    value: RValue,
    mut convert: impl FnMut(RValue) -> Result<T, Error>,
) -> Result<Vec<(String, T)>, Error> {
    let mut names = Vec::new();
    let items = ruby.ary_new();
    if let Some(mapping) = RHash::from_value(value) {
        let entries = ruby.ary_new_capa(mapping.len() * 2);
        mapping.foreach(|key: RValue, item: RValue| {
            entries.push(key)?;
            entries.push(item)?;
            Ok(ForEach::Continue)
        })?;
        for index in (0..entries.len()).step_by(2) {
            names.push(field_name(ruby, entries.entry(index as isize)?)?);
            items.push(entries.entry::<RValue>(index as isize + 1)?)?;
        }
    } else {
        let entries = RArray::from_value(value)
            .ok_or_else(|| unexpected(ruby, "an Array of name and value pairs or a Hash", value))?
            .dup();
        for index in 0..entries.len() {
            let entry = entries.entry::<RValue>(index as isize)?;
            let pair = RArray::from_value(entry)
                .filter(|pair| pair.len() == 2)
                .ok_or_else(|| unexpected(ruby, "a name and value pair", entry))?;
            names.push(field_name(ruby, pair.entry(0)?)?);
            items.push(pair.entry::<RValue>(1)?)?;
        }
    }
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| Ok((name, convert(items.entry(index as isize)?)?)))
        .collect()
}

fn field_name(ruby: &Ruby, key: RValue) -> Result<String, Error> {
    if let Some(symbol) = Symbol::from_value(key) {
        return Ok(symbol.name()?.into_owned());
    }
    if let Some(name) = RString::from_value(key) {
        return name.to_string();
    }
    Err(unexpected(
        ruby,
        "a String or Symbol record field name",
        key,
    ))
}

/* Sum types: one Ruby class per core variant, nested under its sum type, such as
GeniusBench::Verification::HarnessError. Each variant reads only its own fields and
supports is_a? and case/in. TypedData::class_for picks the variant class on wrap.
https://docs.rs/magnus/0.9.3/magnus/trait.TypedData.html#method.class_for
https://docs.ruby-lang.org/en/3.3/syntax/pattern_matching_rdoc.html */
pub(crate) type Shape = &'static [(&'static str, &'static [&'static str])];

pub(crate) trait Variants: TypedData {
    /// Variant class names and their field readers, in core declaration order.
    const SHAPE: Shape;
    fn variant(&self) -> usize;
    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error>;
    fn build(ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error>;
}

macro_rules! sum_type {
    ($type:ident, $name:literal, $data:literal) => {
        impl ::magnus::DataTypeFunctions for $type {}

        unsafe impl ::magnus::TypedData for $type {
            fn class(ruby: &::magnus::Ruby) -> ::magnus::RClass {
                static CLASS: ::magnus::value::Lazy<::magnus::RClass> =
                    ::magnus::value::Lazy::new(|ruby| {
                        ruby.class_object()
                            .const_get::<_, ::magnus::RModule>("GeniusBench")
                            .and_then(|module| module.const_get($name))
                            .expect("GeniusBench sum types are defined at initialization")
                    });
                ruby.get_inner(&CLASS)
            }

            fn data_type() -> &'static ::magnus::DataType {
                static DATA_TYPE: ::magnus::DataType =
                    ::magnus::typed_data::DataTypeBuilder::<$type>::new($data)
                        .free_immediately()
                        .size()
                        .build();
                &DATA_TYPE
            }

            fn class_for(ruby: &::magnus::Ruby, value: &Self) -> ::magnus::RClass {
                $crate::support::variant_class::<Self>(ruby, value.variant())
            }
        }
    };
}
pub(crate) use sum_type;

pub(crate) fn variant_class<T: Variants>(ruby: &Ruby, variant: usize) -> RClass {
    T::class(ruby)
        .const_get(T::SHAPE[variant].0)
        .expect("GeniusBench variant classes are defined at initialization")
}

fn keywords(ruby: &Ruby, args: &[RValue], names: &[&str]) -> Result<[RValue; 3], Error> {
    let nil = ruby.qnil().as_value();
    Ok(match names.len() {
        0 => {
            required::<()>(args, names)?;
            [nil; 3]
        }
        1 => {
            let (first,): (RValue,) = required(args, names)?;
            [first, nil, nil]
        }
        2 => {
            let (first, second): (RValue, RValue) = required(args, names)?;
            [first, second, nil]
        }
        3 => {
            let (first, second, third): (RValue, RValue, RValue) = required(args, names)?;
            [first, second, third]
        }
        count => return Err(argument_error(ruby, format!("{count} fields exceed 3"))),
    })
}

pub(crate) fn construct<T: Variants>(
    ruby: &Ruby,
    class: RClass,
    args: &[RValue],
) -> Result<Obj<T>, Error> {
    let variant = (0..T::SHAPE.len())
        .find(|&variant| variant_class::<T>(ruby, variant).as_raw() == class.as_raw())
        .ok_or_else(|| unexpected(ruby, "a variant class", class.as_value()))?;
    let names = T::SHAPE[variant].1;
    let fields = keywords(ruby, args, names)?;
    Ok(frozen(
        ruby,
        T::build(ruby, variant, &fields[..names.len()])?,
    ))
}

pub(crate) fn field_at<T: Variants, const INDEX: usize>(
    ruby: &Ruby,
    this: &T,
) -> Result<RValue, Error> {
    this.field(ruby, INDEX)
}

pub(crate) fn missing_variant_field(ruby: &Ruby, index: usize) -> Error {
    type_error(ruby, format!("Variant has no field {index}"))
}

pub(crate) fn deconstruct_keys<T: Variants>(
    ruby: &Ruby,
    this: &T,
    _keys: RValue,
) -> Result<RHash, Error> {
    let result = ruby.hash_new();
    for (index, name) in T::SHAPE[this.variant()].1.iter().enumerate() {
        let key = ruby.to_symbol(name);
        result.aset(key, this.field(ruby, index)?)?;
    }
    Ok(result)
}

macro_rules! define_variants {
    ($ruby:expr, $base:expr, $type:ty) => {{
        for (name, fields) in <$type as $crate::support::Variants>::SHAPE {
            let class = $base.define_class(*name, $base)?;
            class.undef_default_alloc_func();
            class.define_singleton_method(
                "new",
                ::magnus::method!($crate::support::construct::<$type>, -1),
            )?;
            class.define_method(
                "deconstruct_keys",
                ::magnus::method!($crate::support::deconstruct_keys::<$type>, 1),
            )?;
            for (index, field) in fields.iter().enumerate() {
                match index {
                    0 => class.define_method(
                        *field,
                        ::magnus::method!($crate::support::field_at::<$type, 0>, 0),
                    )?,
                    1 => class.define_method(
                        *field,
                        ::magnus::method!($crate::support::field_at::<$type, 1>, 0),
                    )?,
                    2 => class.define_method(
                        *field,
                        ::magnus::method!($crate::support::field_at::<$type, 2>, 0),
                    )?,
                    _ => {
                        return Err($crate::support::argument_error(
                            $ruby,
                            format!("{name} has over 3 fields"),
                        ));
                    }
                }
            }
        }
    }};
}
pub(crate) use define_variants;

pub(crate) fn boolean(ruby: &Ruby, value: RValue) -> Result<bool, Error> {
    if value.is_kind_of(ruby.class_true_class()) {
        Ok(true)
    } else if value.is_kind_of(ruby.class_false_class()) {
        Ok(false)
    } else {
        Err(unexpected(ruby, "true or false", value))
    }
}
