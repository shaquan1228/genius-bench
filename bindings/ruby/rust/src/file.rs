use crate::support;
use crate::support::{identity, wrapped};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::typed_data::Obj;
use magnus::{Error, RArray, RModule, RString, Ruby, Value as RValue, function, method};

#[magnus::wrap(class = "GeniusBench::SourceFile", free_immediately, size)]
#[derive(Clone)]
pub(crate) struct SourceFile(pub(crate) core::File);
wrapped!(SourceFile, core::File);

fn file_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<SourceFile>, Error> {
    let (path, contents): (RValue, RValue) = support::required(args, &["path", "contents"])?;
    Ok(support::frozen(
        ruby,
        SourceFile(core::File {
            path: support::text(ruby, path)?,
            contents: support::text(ruby, contents)?,
        }),
    ))
}

fn file_path(ruby: &Ruby, this: &SourceFile) -> RString {
    support::string(ruby, &this.0.path)
}

fn file_contents(ruby: &Ruby, this: &SourceFile) -> RString {
    support::string(ruby, &this.0.contents)
}

pub(crate) fn files(ruby: &Ruby, items: &[core::File]) -> Result<RArray, Error> {
    support::array(
        ruby,
        items
            .iter()
            .map(|file| support::frozen(ruby, SourceFile(file.clone()))),
    )
}

pub(crate) fn core_files(ruby: &Ruby, value: RValue) -> Result<Vec<core::File>, Error> {
    let files = support::objects::<SourceFile>(ruby, value)?;
    Ok(files.into_iter().map(|file| file.0).collect())
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let file = module.define_class("SourceFile", object)?;
    identity!(file, SourceFile);
    file.define_singleton_method("new", function!(file_new, -1))?;
    file.define_method("path", method!(file_path, 0))?;
    file.define_method("contents", method!(file_contents, 0))?;
    Ok(())
}
