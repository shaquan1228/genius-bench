use crate::support;
use crate::support::{Shape, Variants, Wrapped, define_variants, identity, sum_type, wrapped};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::rb_sys::AsRawValue;
use magnus::typed_data::Obj;
use magnus::{
    Error, Float, Integer, IntoValue, RArray, RHash, RModule, RString, Ruby, Value as RValue,
    function, method,
};
use std::collections::HashSet;
use std::fmt;

pub(crate) fn check_value_depth(
    ruby: &Ruby,
    value: &core::Value,
    depth: usize,
) -> Result<(), Error> {
    support::check_depth(ruby, depth + value.nesting_depth(), "Kernel value")
}

fn convert(
    ruby: &Ruby,
    value: RValue,
    active: &mut HashSet<usize>,
    depth: usize,
) -> Result<core::Value, Error> {
    if let Some(native) = native_value(ruby, value, depth)? {
        return Ok(native);
    }
    if let Some(scalar) = scalar_value(ruby, value)? {
        return Ok(scalar);
    }
    let child_depth = depth + 1;
    support::check_depth(ruby, child_depth, "Kernel value")?;
    let address = value.as_raw() as usize;
    if !active.insert(address) {
        return Err(support::argument_error(ruby, "Cyclic kernel value".into()));
    }
    let result = nested_value(ruby, value, active, child_depth);
    active.remove(&address);
    result
}

fn native_value(ruby: &Ruby, value: RValue, depth: usize) -> Result<Option<core::Value>, Error> {
    let native = if let Ok(value) = <&Value>::try_convert(value) {
        &value.0
    } else if let Ok(record) = <&Record>::try_convert(value) {
        &record.0
    } else {
        return Ok(None);
    };
    check_value_depth(ruby, native, depth)?;
    Ok(Some(native.clone()))
}

fn scalar_value(ruby: &Ruby, value: RValue) -> Result<Option<core::Value>, Error> {
    if value.is_nil() {
        return Ok(Some(core::Value::Null));
    }
    if value.is_kind_of(ruby.class_true_class()) {
        return Ok(Some(core::Value::Bool(true)));
    }
    if value.is_kind_of(ruby.class_false_class()) {
        return Ok(Some(core::Value::Bool(false)));
    }
    if let Some(number) = Integer::from_value(value) {
        return Ok(Some(core::Value::Int(number.to_i64()?)));
    }
    if let Some(number) = Float::from_value(value) {
        return Ok(Some(core::Value::Float(number.to_f64())));
    }
    if let Some(text) = RString::from_value(value) {
        return Ok(Some(core::Value::String(text.to_string()?)));
    }
    Ok(None)
}

fn nested_value(
    ruby: &Ruby,
    value: RValue,
    active: &mut HashSet<usize>,
    depth: usize,
) -> Result<core::Value, Error> {
    if RHash::from_value(value).is_some() {
        let fields = support::named(ruby, value, |item| convert(ruby, item, active, depth))?;
        reject_repeated_names(ruby, &fields)?;
        return Ok(core::Value::Record(fields));
    }
    if let Some(items) = RArray::from_value(value) {
        return items
            .into_iter()
            .map(|item| convert(ruby, item, active, depth))
            .collect::<Result<_, Error>>()
            .map(core::Value::List);
    }
    if value.respond_to("to_kernel_value", false)? {
        return convert(ruby, value.funcall("to_kernel_value", ())?, active, depth);
    }
    Err(support::unexpected(ruby, "a kernel value", value))
}

fn reject_repeated_names(ruby: &Ruby, fields: &[(String, core::Value)]) -> Result<(), Error> {
    let mut names = HashSet::new();
    for (name, _) in fields {
        if !names.insert(name) {
            return Err(support::argument_error(
                ruby,
                format!("Duplicate record field: {name}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn host_value(ruby: &Ruby, value: RValue) -> Result<core::Value, Error> {
    convert(ruby, value, &mut HashSet::new(), 0)
}

pub(crate) fn host_values(ruby: &Ruby, value: RValue) -> Result<Vec<core::Value>, Error> {
    support::list(ruby, value)?
        .into_iter()
        .map(|item| host_value(ruby, item))
        .collect()
}

fn host_items(ruby: &Ruby, value: RValue) -> Result<Vec<core::Value>, Error> {
    let mut active = HashSet::new();
    support::list(ruby, value)?
        .into_iter()
        .map(|item| convert(ruby, item, &mut active, 1))
        .collect()
}

fn host_record(ruby: &Ruby, value: RValue) -> Result<Vec<(String, core::Value)>, Error> {
    let mut active = HashSet::new();
    support::named(ruby, value, |item| convert(ruby, item, &mut active, 1))
}

#[derive(Clone)]
pub(crate) struct Value(pub(crate) core::Value);
wrapped!(Value, core::Value);
sum_type!(Value, "Value", c"GeniusBench::Value");

impl Variants for Value {
    const SHAPE: Shape = &[
        ("Null", &[]),
        ("Bool", &["value"]),
        ("Int", &["value"]),
        ("Float", &["value"]),
        ("String", &["value"]),
        ("List", &["items"]),
        ("Record", &["fields"]),
    ];

    fn variant(&self) -> usize {
        match self.0 {
            core::Value::Null => 0,
            core::Value::Bool(_) => 1,
            core::Value::Int(_) => 2,
            core::Value::Float(_) => 3,
            core::Value::String(_) => 4,
            core::Value::List(_) => 5,
            core::Value::Record(_) => 6,
        }
    }

    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error> {
        if index != 0 {
            return Err(support::missing_variant_field(ruby, index));
        }
        Ok(match &self.0 {
            core::Value::Null => return Err(support::missing_variant_field(ruby, index)),
            core::Value::Bool(value) => value.into_value_with(ruby),
            core::Value::Int(value) => ruby.integer_from_i64(*value).as_value(),
            core::Value::Float(value) => ruby.float_from_f64(*value).as_value(),
            core::Value::String(value) => support::string(ruby, value).as_value(),
            core::Value::List(items) => values(ruby, items)?.as_value(),
            core::Value::Record(fields) => named_values(ruby, fields)?.as_value(),
        })
    }

    fn build(ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error> {
        let field = || fields[0];
        Ok(Self(match variant {
            0 => core::Value::Null,
            1 => core::Value::Bool(support::boolean(ruby, field())?),
            2 => core::Value::Int(support::integer(ruby, field())?),
            3 => core::Value::Float(
                Float::from_value(field())
                    .ok_or_else(|| support::unexpected(ruby, "a Float", field()))?
                    .to_f64(),
            ),
            4 => core::Value::String(support::text(ruby, field())?),
            5 => core::Value::List(host_items(ruby, field())?),
            _ => core::Value::Record(host_record(ruby, field())?),
        }))
    }
}

fn plain(ruby: &Ruby, value: &core::Value) -> Result<RValue, Error> {
    Ok(match value {
        core::Value::Null => ruby.qnil().as_value(),
        core::Value::Bool(value) => value.into_value_with(ruby),
        core::Value::Int(value) => ruby.integer_from_i64(*value).as_value(),
        core::Value::Float(value) => ruby.float_from_f64(*value).as_value(),
        core::Value::String(value) => support::string(ruby, value).as_value(),
        core::Value::List(items) => {
            let list = ruby.ary_new_capa(items.len());
            for item in items {
                list.push(plain(ruby, item)?)?;
            }
            list.as_value()
        }
        core::Value::Record(fields) => {
            let record = ruby.hash_new();
            let mut names = HashSet::new();
            for (name, item) in fields {
                if names.insert(name.as_str()) {
                    record.aset(support::string(ruby, name), plain(ruby, item)?)?;
                }
            }
            record.as_value()
        }
    })
}

fn value_to_ruby(ruby: &Ruby, this: &Value) -> Result<RValue, Error> {
    plain(ruby, &this.0)
}

fn value_from_ruby(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Value>, Error> {
    let (value,): (RValue,) = support::required(args, &["value"])?;
    Ok(support::frozen(ruby, Value(host_value(ruby, value)?)))
}

pub(crate) fn values(ruby: &Ruby, items: &[core::Value]) -> Result<RArray, Error> {
    support::array(
        ruby,
        items
            .iter()
            .map(|item| support::frozen(ruby, Value(item.clone()))),
    )
}

pub(crate) fn named_values(ruby: &Ruby, items: &[(String, core::Value)]) -> Result<RArray, Error> {
    support::pairs(
        ruby,
        items
            .iter()
            .map(|(name, item)| (name.clone(), support::frozen(ruby, Value(item.clone())))),
    )
}

fn value_get(ruby: &Ruby, this: &Value, args: &[RValue]) -> Result<Option<Obj<Value>>, Error> {
    let (path,): (RValue,) = support::required(args, &["path"])?;
    Ok(this
        .0
        .get(&support::texts(ruby, path)?)
        .map(|value| support::frozen(ruby, Value(value.clone()))))
}

fn value_equal_to(ruby: &Ruby, this: &Value, args: &[RValue]) -> Result<bool, Error> {
    let (other,): (RValue,) = support::required(args, &["other"])?;
    Ok(this.0.equal(&host_value(ruby, other)?))
}

#[magnus::wrap(class = "GeniusBench::Record", free_immediately, size)]
#[derive(Clone)]
struct Record(pub(crate) core::Value);

impl Wrapped for Record {
    type Inner = core::Value;

    fn inner(&self) -> &Self::Inner {
        &self.0
    }

    fn inspect_value(&self) -> impl fmt::Debug + '_ {
        self.fields()
    }
}

impl Record {
    fn fields(&self) -> &[(String, core::Value)] {
        let core::Value::Record(fields) = &self.0 else {
            unreachable!("Record holds a core record")
        };
        fields
    }
}

fn record_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Record>, Error> {
    let (fields,): (RValue,) = support::required(args, &["fields"])?;
    let fields = host_record(ruby, fields)?;
    Ok(support::frozen(ruby, Record(core::Value::Record(fields))))
}

fn record_fields(ruby: &Ruby, this: &Record) -> Result<RArray, Error> {
    named_values(ruby, this.fields())
}

fn record_to_kernel_value(ruby: &Ruby, this: &Record) -> Obj<Value> {
    support::frozen(ruby, Value(this.0.clone()))
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let value = module.define_class("Value", object)?;
    identity!(value, Value);
    value.define_singleton_method("from_ruby", function!(value_from_ruby, -1))?;
    value.define_method("get", method!(value_get, -1))?;
    value.define_method("equal_to?", method!(value_equal_to, -1))?;
    value.define_method("to_ruby", method!(value_to_ruby, 0))?;
    define_variants!(ruby, value, Value);

    let record = module.define_class("Record", object)?;
    identity!(record, Record);
    record.define_singleton_method("new", function!(record_new, -1))?;
    record.define_method("fields", method!(record_fields, 0))?;
    record.define_method("to_kernel_value", method!(record_to_kernel_value, 0))?;
    Ok(())
}
