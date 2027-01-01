pub(crate) enum NotABase {
    Scheme,
    Query,
    Address(crate::NotAnAddress),
}

#[cfg(not(test))]
pub(crate) fn of_lane(_row: &str) -> Option<(&str, u64)> {
    None
}

#[cfg(test)]
pub(crate) fn lane(base: &str, chain: u64) -> String {
    format!("{base}#rest={chain}")
}

#[cfg(test)]
pub(crate) fn of_lane(row: &str) -> Option<(&str, u64)> {
    let (base, chain) = row.rsplit_once("#rest=")?;
    Some((base, chain.parse().ok()?))
}

pub(crate) fn base_of(base: &str) -> Result<(), NotABase> {
    match crate::read_address(base) {
        Ok(t) if t.scheme != crate::Scheme::Https => Err(NotABase::Scheme),
        Ok(t) if t.path.contains('?') => Err(NotABase::Query),
        Ok(_) => Ok(()),
        Err(why) => Err(NotABase::Address(why)),
    }
}
