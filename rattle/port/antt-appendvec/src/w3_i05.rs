//! W3-I05: Append operation helpers.
use crate::w3_i01::{AppendVecError, Writer};

pub fn append_one<T>(writer: &mut Writer<T>, value: T) -> Result<usize, AppendVecError> {
    writer.push(value)
}

pub fn append_many<T, I: IntoIterator<Item = T>>(
    writer: &mut Writer<T>,
    items: I,
) -> Result<(usize, usize), AppendVecError> {
    writer.push_batch(items)
}
