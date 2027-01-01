use eravon::json::Value;
use zikaron_webread::send as family;

pub use zikaron_webread::send::{unheld, Fees, Unheld, Unsigned, DATA_FEE_ORACLE, REPLACE_BUMP_PERCENT};

pub const GAS_LIMIT: u64 = 16_777_216;

pub fn limit_for(estimate: u64) -> u64 {
    let whole = family::limit_for(estimate);
    if estimate <= GAS_LIMIT { whole.min(GAS_LIMIT) } else { whole }
}

pub fn data_fee<T>(tx: &Unsigned, ask: &mut dyn FnMut(&str, &Value) -> Result<Value, T>, shape: &dyn Fn(&str, &Value) -> T) -> Result<u128, T> {
    let at = Value::Str(eravon::hexfmt::encode(&DATA_FEE_ORACLE));
    let code = ask("eth_getCode", &Value::Arr(vec![at.clone(), Value::Str("latest".into())]))?;
    if code.as_str().and_then(eravon::hexfmt::decode).ok_or_else(|| shape("eth_getCode", &code))?.is_empty() {
        return Ok(0);
    }
    let call = Value::Obj(vec![("data".into(), Value::Str(eravon::hexfmt::encode(&family::data_fee_call(&tx.payload())))), ("to".into(), at)]);
    let fee = ask("eth_call", &Value::Arr(vec![call, Value::Str("latest".into())]))?;
    family::data_fee_of(&fee).ok_or_else(|| shape("eth_call", &fee))
}
