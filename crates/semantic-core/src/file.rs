/* Fixture files: immutable initial state, the seed for file and non-file environments.
https://inspect.aisi.org.uk/datasets.html#sample-files
https://docs.harborframework.com/tasks/environment */
/// A named text file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct File {
    /// A relative path of ASCII letters, digits, `_`, `-`, and `.`.
    pub path: String,
    /// The file's text.
    pub contents: String,
}

impl File {
    pub(crate) fn is_valid_path(path: &str) -> bool {
        let mut bytes = path.bytes();
        let Some(first) = bytes.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == b'_')
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    }
}
