use std::fmt;
use std::num::ParseIntError;

pub use backend::errors::{CommandInvocationError, DatabaseError, ParseError, ValidationError};

#[derive(Debug)]
pub struct DataParsingError {
    message: String,
}

impl From<String> for DataParsingError {
    fn from(value: String) -> Self {
        Self { message: value }
    }
}

impl From<&str> for DataParsingError {
    fn from(value: &str) -> Self {
        Self {
            message: value.to_string(),
        }
    }
}

impl fmt::Display for DataParsingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<ParseIntError> for DataParsingError {
    fn from(value: ParseIntError) -> Self {
        DataParsingError {
            message: value.to_string(),
        }
    }
}

impl std::error::Error for DataParsingError {}
