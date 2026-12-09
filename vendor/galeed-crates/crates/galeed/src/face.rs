use crate::hexform;
use crate::json::Value;
use crate::sign::Signed;

pub fn signed_value(s: &Signed) -> Value {
    let hex = |b: &[u8]| Value::Str(hexform::encode(b));
    Value::Obj(vec![
        ("digest".into(), hex(&s.digest)),
        ("presig".into(), hex(&s.presig)),
        ("sig".into(), hex(&s.sig)),
        ("signer".into(), hex(&s.signer)),
    ])
}
