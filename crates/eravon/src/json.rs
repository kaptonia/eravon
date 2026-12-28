pub use zikaron_core::json::*;

use crate::tokens::CanonToken as Token;
use crate::trace;

pub fn parse(b: &[u8]) -> Result<Value, Token> {
    trace::mark(trace::K1);
    zikaron_core::json::parse(b)
}

pub fn canon_bytes(v: &Value) -> Vec<u8> {
    trace::mark(trace::K1);
    zikaron_core::json::canon_bytes(v)
}

pub fn parse_tests_1_3(b: &[u8]) -> Result<Value, Token> {
    trace::mark(trace::K1);
    zikaron_core::json::parse_tests_1_3(b)
}

pub fn parse_tests_1_5(b: &[u8]) -> Result<Value, Token> {
    trace::mark(trace::K1);
    zikaron_core::json::parse_tests_1_5(b)
}

pub fn accept(b: &[u8]) -> Result<Value, Token> {
    trace::mark(trace::K1);
    zikaron_core::json::accept(b)
}
